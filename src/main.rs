mod app;
mod debugger;
mod editor;
mod terminal;
mod workspace;

use app::App;

fn load_window_icon() -> Option<iced::window::Icon> {
    let bytes = include_bytes!("../assets/icon.png");
    if bytes.is_empty() {
        return None;
    }
    iced::window::icon::from_file_data(bytes, Some(image::ImageFormat::Png)).ok()
}

fn main() -> iced::Result {
    let settings = iced::window::Settings {
        size: iced::Size::new(1440.0, 900.0),
        min_size: Some(iced::Size::new(960.0, 600.0)),
        position: iced::window::Position::Centered,
        icon: load_window_icon(),
        ..Default::default()
    };

    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme_iced)
        .subscription(App::subscription)
        .window(settings)
        .antialiasing(true)
        .run()
}
