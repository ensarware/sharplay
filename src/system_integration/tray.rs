use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use eframe::egui;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use super::window;
use crate::{
    audio::{Command, Engine},
    i18n::Strings,
};

pub struct Tray {
    _icon: TrayIcon,
    items: [MenuItem; 5],
}

impl Tray {
    pub fn new(
        hwnd: isize,
        engine: Engine,
        ctx: egui::Context,
        quit: Arc<AtomicBool>,
        text: &Strings,
    ) -> Option<Self> {
        let item = |id: &str, label: &str| MenuItem::with_id(id, label, true, None);
        let items = [
            item("show", text.tray_show),
            item("toggle", text.play_pause),
            item("previous", text.previous),
            item("next", text.next),
            item("quit", text.quit),
        ];
        let menu = Menu::new();
        for entry in &items {
            menu.append(entry).ok()?;
        }
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(crate::brand::NAME)
            .with_icon(icon_image()?)
            .build()
            .ok()?;

        let repaint = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            match event.id.0.as_str() {
                "show" => window::show(hwnd),
                "toggle" => engine.send(Command::Toggle),
                "previous" => engine.send(Command::Previous),
                "next" => engine.send(Command::Next),
                "quit" => {
                    quit.store(true, Ordering::Release);
                    window::show(hwnd);
                    repaint.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            repaint.request_repaint();
        }));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(hwnd);
                ctx.request_repaint();
            }
        }));
        Some(Self { _icon: icon, items })
    }

    pub fn relabel(&self, text: &Strings) {
        let labels = [text.tray_show, text.play_pause, text.previous, text.next, text.quit];
        for (item, label) in self.items.iter().zip(labels) {
            item.set_text(label);
        }
    }
}

fn icon_image() -> Option<Icon> {
    let (rgba, width, height) = crate::brand::logo(32)?;
    Icon::from_rgba(rgba, width, height).ok()
}
