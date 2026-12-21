//! Atmospheric game-scene backdrop canvas for the OSD & Sensors Live Preview.

use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::{Color, Point, Rectangle, Size};

pub(crate) struct SceneBackdrop {
    pub(crate) bright: bool,
}

impl<M> canvas::Program<M> for SceneBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        if self.bright {
            frame.fill_rectangle(
                Point::ORIGIN,
                Size::new(w, h),
                Color::from_rgb8(0x6D, 0xA8, 0xE8),
            );
            frame.fill_rectangle(
                Point::new(0.0, h * 0.42),
                Size::new(w, h * 0.58),
                Color::from_rgb8(0x9C, 0xCB, 0xF5),
            );
            frame.fill(
                &Path::circle(Point::new(w * 0.78, h * 0.28), 26.0),
                Color::from_rgba8(0xFF, 0xFA, 0xE0, 0.85),
            );
            frame.fill(
                &Path::circle(Point::new(w * 0.22, h * 0.28), 28.0),
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.38),
            );
            frame.fill(
                &Path::circle(Point::new(w * 0.28, h * 0.24), 22.0),
                Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.45),
            );
            let hills = Path::new(|b| {
                b.move_to(Point::new(0.0, h));
                b.line_to(Point::new(0.0, h * 0.72));
                b.line_to(Point::new(w * 0.18, h * 0.58));
                b.line_to(Point::new(w * 0.36, h * 0.70));
                b.line_to(Point::new(w * 0.58, h * 0.52));
                b.line_to(Point::new(w * 0.78, h * 0.68));
                b.line_to(Point::new(w, h * 0.56));
                b.line_to(Point::new(w, h));
                b.close();
            });
            frame.fill(&hills, Color::from_rgb8(0x3D, 0x6B, 0x4E));
        } else {
            frame.fill_rectangle(
                Point::ORIGIN,
                Size::new(w, h),
                Color::from_rgb8(0x0B, 0x10, 0x1E),
            );
            frame.fill_rectangle(
                Point::new(0.0, h * 0.35),
                Size::new(w, h * 0.35),
                Color::from_rgb8(0x14, 0x1E, 0x35),
            );
            frame.fill(
                &Path::circle(Point::new(w * 0.72, h * 0.55), 70.0),
                Color::from_rgba8(0x3B, 0x82, 0xF6, 0.12),
            );
            let ridge_far = Path::new(|b| {
                b.move_to(Point::new(0.0, h));
                b.line_to(Point::new(0.0, h * 0.68));
                b.line_to(Point::new(w * 0.16, h * 0.48));
                b.line_to(Point::new(w * 0.34, h * 0.66));
                b.line_to(Point::new(w * 0.54, h * 0.42));
                b.line_to(Point::new(w * 0.74, h * 0.62));
                b.line_to(Point::new(w * 0.88, h * 0.46));
                b.line_to(Point::new(w, h * 0.60));
                b.line_to(Point::new(w, h));
                b.close();
            });
            frame.fill(&ridge_far, Color::from_rgb8(0x0F, 0x17, 0x2A));
            let ridge_near = Path::new(|b| {
                b.move_to(Point::new(0.0, h));
                b.line_to(Point::new(0.0, h * 0.80));
                b.line_to(Point::new(w * 0.25, h * 0.66));
                b.line_to(Point::new(w * 0.52, h * 0.78));
                b.line_to(Point::new(w * 0.76, h * 0.62));
                b.line_to(Point::new(w, h * 0.76));
                b.line_to(Point::new(w, h));
                b.close();
            });
            frame.fill(&ridge_near, Color::from_rgb8(0x08, 0x0C, 0x16));
            let ret = Stroke::default()
                .with_color(Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.14))
                .with_width(1.0);
            frame.stroke(&Path::circle(Point::new(w * 0.5, h * 0.5), 8.0), ret);
        }
        vec![frame.into_geometry()]
    }
}
