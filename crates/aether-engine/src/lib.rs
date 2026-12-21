#![forbid(unsafe_code)]
//! Core Aether engine: polling thread, fan hysteresis, OC watchdog, app filter, profiles, updater.

pub mod app_filter;
pub mod fan_controller;
pub mod frametime;
pub mod ipc;
pub mod profiles;
pub mod runtime;
pub mod shell_bridge;
#[cfg(not(feature = "ms_store"))]
pub mod updater;
pub mod watchdog;

pub use app_filter::{
    AppFilterDecision, AutoProfileSwitcher, BUILTIN_DENYLIST, DiscoveredAppWithIcon,
    DiscoveredGame, SmartAppFilter, discover_installed_games, discover_system_apps,
    extract_app_icon, parse_epic_manifest, parse_steam_appmanifest, parse_steam_library_folders,
    scan_epic_manifests_dir, scan_steam_root,
};
pub use arc_swap::ArcSwap as Bus;
pub use fan_controller::FanController;
pub use frametime::FrametimeTracker;
pub use ipc::{IpcRequest, IpcResponse};
pub use profiles::ProfileStore;
pub use runtime::{EngineBackendMode, EngineCmd, EngineEvent, EngineHandle};
pub use shell_bridge::{ShellBridge, ShellEvent};
pub use watchdog::{OcWatchdog, WatchdogState};

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use aether_core::{FanCurve, GpuTuningRequest, OverlayState, ProgramRule};
    use aether_hal_trait::MockGpuBackend;

    use super::*;

    fn temp_lock_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aether_engine_test_{}_{}",
            std::process::id(),
            name
        ));
        let _ = fs::create_dir_all(&dir);
        dir.join("pending_oc.lock")
    }

    #[test]
    fn watchdog_two_phase_and_crash_rollback() {
        let lock = temp_lock_path("watchdog");
        let _ = fs::remove_file(&lock);
        let t0 = Instant::now();

        let mut wd = OcWatchdog::new(&lock, Duration::from_secs(10));
        assert_eq!(wd.check_startup_lock(), WatchdogState::Clean);

        wd.arm_before_apply("core+100", t0).unwrap();
        assert!(lock.exists());

        // Not cleared before 10 healthy seconds.
        assert!(!wd.record_healthy_tick(t0 + Duration::from_secs(5)));
        // Fault resets healthy timer.
        wd.record_fault();
        assert!(!wd.record_healthy_tick(t0 + Duration::from_secs(12)));
        // Cleared only after a fresh continuous 10 s window.
        assert!(wd.record_healthy_tick(t0 + Duration::from_secs(23)));
        assert!(!lock.exists());

        // Simulate crash leaving lock on disk.
        wd.arm_before_apply("unstable_oc", t0).unwrap();
        drop(wd);
        let mut reboot_wd = OcWatchdog::new(&lock, Duration::from_secs(10));
        assert!(matches!(
            reboot_wd.check_startup_lock(),
            WatchdogState::Tripped { .. }
        ));
        // Must refuse to re-arm while tripped until the user explicitly acknowledges.
        assert!(reboot_wd.arm_before_apply("ignored", t0).is_err());
        reboot_wd.clear_after_user_ack().unwrap();
        assert!(!lock.exists());
    }

    #[test]
    fn fan_hysteresis_and_slew_limit() {
        let curve = FanCurve::balanced_default();
        let mut ctrl = FanController::new(2.5, 5.0);
        ctrl.reset(35.0);

        let d0 = ctrl.step(45.0, 1.0, &curve).get();
        // Jitter within ±2.5°C should not change target duty.
        let d1 = ctrl.step(47.0, 1.0, &curve).get();
        let d2 = ctrl.step(43.5, 1.0, &curve).get();
        assert_eq!(d0, d1);
        assert_eq!(d1, d2);

        // Big jump to 90°C (target 100%) must slew at max 5%/s.
        let stepped = ctrl.step(90.0, 1.0, &curve).get();
        assert!(stepped <= d0 + 5, "slew exceeded: {d0} -> {stepped}");
    }

    #[test]
    fn engine_restores_auto_fans_on_drop_and_handles_tdr() {
        let lock = temp_lock_path("runtime");
        let _ = fs::remove_file(&lock);
        let mock = MockGpuBackend::new_default();
        let probe = mock.clone();

        {
            let engine = EngineHandle::spawn(
                Box::new(mock.clone()),
                Some(Box::new(mock)),
                lock.clone(),
                Duration::from_millis(20),
                Duration::from_millis(80),
            )
            .unwrap();

            let req = GpuTuningRequest::stock(&engine.gpu_info().limits);
            engine.send(EngineCmd::ApplyTuning(req)).unwrap();
            probe.inject_tdr();
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut snap = engine.latest_snapshot();
            while snap.gpus.is_empty() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(15));
                snap = engine.latest_snapshot();
            }
            assert!(!snap.gpus.is_empty());
        }
        assert!(
            probe.auto_fan_restore_count() >= 1,
            "expected restore_auto_fans() on EngineHandle drop"
        );
        let _ = fs::remove_file(&lock);
    }

    #[test]
    fn smart_app_filter_blocks_non_games_and_parses_steam() {
        let filter = SmartAppFilter::new(
            vec![ProgramRule {
                exe_name: "Client-Win64-Shipping.exe".into(),
                exe_path: None,
                display_name: "Sample Game".into(),
                category: "Game".into(),
                overlay_state: OverlayState::Active,
                profile_slot: Some(3),
                fps_limit: Some(120),
                user_override: false,
            }],
            true,
        );
        assert_eq!(
            filter.evaluate_process("chrome.exe", None).overlay_state,
            OverlayState::Excluded
        );
        assert_eq!(
            filter.evaluate_process("Discord.exe", None).overlay_state,
            OverlayState::Excluded
        );
        assert_eq!(
            filter.evaluate_process("Code.exe", None).overlay_state,
            OverlayState::Excluded
        );
        assert_eq!(
            filter
                .evaluate_process("unknown_app.exe", None)
                .overlay_state,
            OverlayState::Excluded
        );
        assert_eq!(
            filter
                .evaluate_process("Client-Win64-Shipping.exe", None)
                .overlay_state,
            OverlayState::Active
        );

        let vdf = r#""libraryfolders" { "0" { "path" "D:\\SteamLibrary" } }"#;
        let libs = parse_steam_library_folders(vdf);
        assert_eq!(libs.len(), 1);
        let acf = r#""AppState" { "name" "Elden Ring" "installdir" "ELDEN RING" }"#;
        let game = parse_steam_appmanifest(acf).unwrap();
        assert_eq!(game.title, "Elden Ring");
    }

    #[test]
    fn profile_store_round_trip_and_lock_guard() {
        let path = temp_lock_path("profiles").with_file_name("aether.toml");
        let store = ProfileStore::new(&path);
        let mut cfg = aether_core::AetherConfig::default();
        store.save_atomic(&cfg).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.active_profile_slot, 1);

        cfg.profiles_locked = true;
        let mut slot = cfg.profiles[2].clone();
        slot.core_clock_offset_mhz = 99;
        assert!(ProfileStore::save_slot(&mut cfg, slot).is_err());
        let _ = fs::remove_file(&path);
    }

    #[cfg(not(feature = "ms_store"))]
    #[test]
    fn updater_manifest_sha256_and_ed25519() {
        use ed25519_dalek::{Signer, SigningKey};

        let json = r#"{
            "version": "0.2.0",
            "notes_url": "https://github.com/AmerAlreyahi/Vectra/releases/tag/v0.2.0",
            "assets": {
                "windows-x64": { "url": "https://example.com/aether.exe", "sha256": "abc" }
            }
        }"#;
        assert!(updater::parse_and_compare("0.1.0", json).unwrap().is_some());
        assert!(updater::parse_and_compare("0.2.0", json).unwrap().is_none());

        assert!(!updater::verify_sha256(
            b"aether",
            "e11a8474c2452f0be4fb073fd748a89a870108a7f8a363c3e32dbbb09fa5d8bb"
        ));
        let digest = <sha2::Sha256 as sha2::Digest>::digest(b"aether");
        let expected: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert!(updater::verify_sha256(b"aether", &expected));

        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = sk.verifying_key();
        let sig = sk.sign(json.as_bytes());
        assert!(updater::verify_manifest_signature(
            json.as_bytes(),
            &sig.to_bytes(),
            pk.as_bytes()
        ));
        assert!(!updater::verify_manifest_signature(
            b"tampered",
            &sig.to_bytes(),
            pk.as_bytes()
        ));
    }

    #[test]
    fn frametime_tracker_computes_lows() {
        let (mut prod, mut cons) = rtrb::RingBuffer::<f32>::new(128);
        for _ in 0..98 {
            prod.push(10.0).unwrap(); // 100 FPS
        }
        prod.push(20.0).unwrap(); // 50 FPS
        prod.push(25.0).unwrap(); // 40 FPS

        let mut tracker = FrametimeTracker::new(100);
        assert_eq!(tracker.drain_from(&mut cons), 100);
        let stats = tracker.snapshot();
        assert!(stats.fps > 90.0 && stats.fps < 100.0);
        assert!((stats.p1_low_fps - 50.0).abs() < 0.5);
        assert!((stats.p01_low_fps - 40.0).abs() < 0.5);
    }

    #[test]
    fn auto_profile_switcher_and_ipc_round_trip() {
        let filter = SmartAppFilter::new(
            vec![ProgramRule {
                exe_name: "game.exe".into(),
                exe_path: None,
                display_name: "Game".into(),
                category: "Game".into(),
                overlay_state: OverlayState::Active,
                profile_slot: Some(4),
                fps_limit: Some(141),
                user_override: false,
            }],
            true,
        );
        let mut sw = AutoProfileSwitcher::new(1, 3);
        assert_eq!(sw.on_foreground(&filter, "chrome.exe", None), None);
        assert_eq!(sw.on_foreground(&filter, "game.exe", None), Some(4));
        assert_eq!(sw.on_foreground(&filter, "game.exe", None), None);
        assert_eq!(sw.on_foreground(&filter, "Discord.exe", None), Some(1));

        let path = temp_lock_path("ipc").with_file_name("aether_test.sock");
        let p_srv = path.clone();
        #[cfg(unix)]
        let srv = std::thread::spawn(move || {
            ipc::serve_once_unix(&p_srv, |req| match req {
                IpcRequest::Status => IpcResponse::Status {
                    version: "0.1.0".into(),
                    active_profile: 3,
                    watchdog_tripped: false,
                },
                _ => IpcResponse::Ok,
            })
            .unwrap();
        });
        #[cfg(not(unix))]
        let srv = std::thread::spawn(move || {
            ipc::serve_once_loopback(&p_srv, |req| match req {
                IpcRequest::Status => IpcResponse::Status {
                    version: "0.1.0".into(),
                    active_profile: 3,
                    watchdog_tripped: false,
                },
                _ => IpcResponse::Ok,
            })
            .unwrap();
        });

        for _ in 0..40 {
            if path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        #[cfg(unix)]
        let resp = ipc::send_unix(&path, &IpcRequest::Status).unwrap();
        #[cfg(not(unix))]
        let resp = ipc::send_loopback(&path, &IpcRequest::Status).unwrap();
        srv.join().unwrap();
        assert!(matches!(
            resp,
            IpcResponse::Status {
                active_profile: 3,
                ..
            }
        ));

        // Persistent multi-request loop test: Ping -> Status -> Shutdown.
        let loop_path = temp_lock_path("ipc_loop").with_file_name("aether_loop.sock");
        let lp_srv = loop_path.clone();
        let mut seen = Vec::new();
        #[cfg(unix)]
        let srv2 = std::thread::spawn(move || {
            ipc::serve_loop_unix(&lp_srv, |req| {
                seen.push(req.clone());
                match req {
                    IpcRequest::Ping => IpcResponse::Pong,
                    IpcRequest::Status => IpcResponse::Status {
                        version: "0.1.0".into(),
                        active_profile: 3,
                        watchdog_tripped: false,
                    },
                    _ => IpcResponse::Ok,
                }
            })
            .unwrap();
            seen
        });
        #[cfg(not(unix))]
        let srv2 = std::thread::spawn(move || {
            ipc::serve_loop_loopback(&lp_srv, |req| {
                seen.push(req.clone());
                match req {
                    IpcRequest::Ping => IpcResponse::Pong,
                    IpcRequest::Status => IpcResponse::Status {
                        version: "0.1.0".into(),
                        active_profile: 3,
                        watchdog_tripped: false,
                    },
                    _ => IpcResponse::Ok,
                }
            })
            .unwrap();
            seen
        });
        for _ in 0..40 {
            if loop_path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        #[cfg(unix)]
        {
            assert_eq!(
                ipc::send_unix(&loop_path, &IpcRequest::Ping).unwrap(),
                IpcResponse::Pong
            );
            assert!(matches!(
                ipc::send_unix(&loop_path, &IpcRequest::ApplyProfile(4)).unwrap(),
                IpcResponse::Ok
            ));
            assert_eq!(
                ipc::send_unix(&loop_path, &IpcRequest::Shutdown).unwrap(),
                IpcResponse::Ok
            );
        }
        #[cfg(not(unix))]
        {
            assert_eq!(
                ipc::send_loopback(&loop_path, &IpcRequest::Ping).unwrap(),
                IpcResponse::Pong
            );
            assert!(matches!(
                ipc::send_loopback(&loop_path, &IpcRequest::ApplyProfile(4)).unwrap(),
                IpcResponse::Ok
            ));
            assert_eq!(
                ipc::send_loopback(&loop_path, &IpcRequest::Shutdown).unwrap(),
                IpcResponse::Ok
            );
        }
        assert_eq!(srv2.join().unwrap().len(), 3);

        // Epic Games `.item` manifest + default config path check.
        let epic_json = r#"{"DisplayName":"Alan Wake 2","InstallLocation":"D:\\Games\\AlanWake2"}"#;
        let epic_game = parse_epic_manifest(epic_json).unwrap();
        assert_eq!(epic_game.title, "Alan Wake 2");
        assert_eq!(epic_game.source, "Epic");
        assert!(ProfileStore::default_config_path().ends_with("aether.toml"));
        assert!(ProfileStore::default_lock_path().ends_with("pending_oc.lock"));
    }

    #[cfg(not(feature = "ms_store"))]
    #[test]
    fn updater_rejects_tampered_and_stages_verified_binary() {
        use ed25519_dalek::{Signer, SigningKey};
        let payload = b"authentic-aether-binary";
        let digest = <sha2::Sha256 as sha2::Digest>::digest(payload);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        let sk = SigningKey::from_bytes(&[9u8; 32]);
        let pk = sk.verifying_key();
        let sig = sk.sign(payload).to_bytes();

        let dest = temp_lock_path("upd").with_file_name("staged.bin");
        let _ = fs::remove_file(&dest);
        assert!(
            updater::stage_verified_update(b"tampered", &hex, &sig, pk.as_bytes(), &dest).is_err()
        );
        assert!(!dest.exists());
        updater::stage_verified_update(payload, &hex, &sig, pk.as_bytes(), &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), payload);
        let _ = fs::remove_file(&dest);
    }

    #[test]
    fn live_command_updates_and_game_discovery_work() {
        let lock = temp_lock_path("cmd_updates");
        let _ = fs::remove_file(&lock);
        let engine = EngineHandle::spawn_mock_with_options(
            lock,
            Duration::from_millis(20),
            Duration::from_millis(80),
            aether_core::OsdConfig::default(),
            Vec::new(),
            false,
        )
        .unwrap();
        assert_eq!(engine.backend_mode(), EngineBackendMode::Mock);
        assert_eq!(engine.all_gpus().len(), 1);

        let next_osd = aether_core::OsdConfig {
            enabled: false,
            ..Default::default()
        };
        engine.send(EngineCmd::UpdateOsdConfig(next_osd)).unwrap();
        engine
            .send(EngineCmd::UpdateProgramRules(vec![ProgramRule {
                exe_name: "game.exe".into(),
                exe_path: None,
                display_name: "Game".into(),
                category: "Game".into(),
                overlay_state: OverlayState::Active,
                profile_slot: Some(3),
                fps_limit: Some(120),
                user_override: false,
            }]))
            .unwrap();
        engine
            .send(EngineCmd::SetPollInterval(Duration::from_millis(50)))
            .unwrap();
        std::thread::sleep(Duration::from_millis(60));
        assert!(!engine.osd_config_bus().load().enabled);

        // Auto-discovery never panics even when game launchers are absent.
        let discovered = discover_installed_games();
        assert!(discovered.iter().all(|r| r.category == "Game"));
    }
}
