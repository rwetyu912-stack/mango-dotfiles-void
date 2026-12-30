use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{gdk, gio};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

const CSS: &str = r#"
* { font-family: "JetBrainsMono Nerd Font", "Noto Sans", sans-serif; font-size: 13px; }
window { background-color: #202030; color: #A6ADC8; }
.ap-title { font-size: 16px; font-weight: 700; color: #E8C07D; }
.ap-msg { color: #A6ADC8; }
entry { background-image: none; background-color: #1B1D2E; color: #CDD6F4; border: 1px solid #46485A; border-radius: 4px; padding: 8px 10px; min-height: 0; }
entry:focus, entry:focus-within { border-color: #E8C07D; outline: none; box-shadow: none; }
button { background-image: none; border-radius: 4px; padding: 7px 14px; min-height: 0; border: 1px solid #46485A; background-color: #2A2A3E; color: #CDD6F4; font-weight: 500; }
button:hover { background-image: none; background-color: #34354D; }
button.suggested { background-image: none; background-color: #E8C07D; color: #202030; border-color: #E8C07D; font-weight: 700; }
button.suggested:hover { background-image: none; background-color: #F0CE91; border-color: #F0CE91; }
"#;

struct State {
    application: gtk::Application,
    entry: Option<gtk::PasswordEntry>,
    ok: bool,
}

impl State {
    fn quit(&mut self, ok: bool) {
        self.ok = ok;
        self.application.quit();
    }
}

fn main() {
    let prompt = std::env::args()
        .nth(1)
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| "RyuMart membutuhkan kata sandi sudo:".to_string());

    let application = gtk::Application::builder()
        .application_id("id.topi.RyuMartAskpass")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let state = Rc::new(RefCell::new(State {
        application: application.clone(),
        entry: None,
        ok: false,
    }));

    let state_activate = Rc::clone(&state);
    application.connect_activate(move |app| {
        let provider = gtk::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let win = gtk::ApplicationWindow::new(app);
        win.set_title(Some("Autentikasi RyuMart"));
        win.set_default_size(440, 180);
        win.set_resizable(false);
        win.set_icon_name(Some("ryumart"));

        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
        box_.set_margin_top(18);
        box_.set_margin_bottom(14);
        box_.set_margin_start(18);
        box_.set_margin_end(18);

        let title = gtk::Label::new(Some("Autentikasi sudo"));
        title.add_css_class("ap-title");
        title.set_xalign(0.0);
        box_.append(&title);

        let msg = gtk::Label::new(Some(&prompt));
        msg.add_css_class("ap-msg");
        msg.set_xalign(0.0);
        msg.set_wrap(true);
        msg.set_max_width_chars(48);
        box_.append(&msg);

        let entry = gtk::PasswordEntry::new();
        entry.set_hexpand(true);
        entry.set_text("");
        box_.append(&entry);

        let btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        btns.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label("Batal");
        let ok = gtk::Button::with_label("Lanjut");
        ok.add_css_class("suggested");
        btns.append(&cancel);
        btns.append(&ok);
        box_.append(&btns);

        win.set_child(Some(&box_));
        win.present();
        entry.grab_focus();

        {
            let mut st = state_activate.borrow_mut();
            st.entry = Some(entry.clone());
        }

        let st_activate = Rc::clone(&state_activate);
        entry.connect_activate(move |e| {
            submit(&st_activate, e);
        });

        {
            let st_ok = Rc::clone(&state_activate);
            ok.connect_clicked(move |_| {
                let entry = st_ok.borrow().entry.clone();
                if let Some(entry) = entry {
                    submit(&st_ok, &entry);
                }
            });
        }
        {
            let st_cancel = Rc::clone(&state_activate);
            cancel.connect_clicked(move |_| {
                st_cancel.borrow_mut().quit(false);
            });
        }
        {
            let st_close = Rc::clone(&state_activate);
            win.connect_close_request(move |_| {
                st_close.borrow_mut().quit(false);
                gtk::glib::Propagation::Proceed
            });
        }
    });

    let code = application.run_with_args(&["ryumart-askpass"]);
    let ok = state.borrow().ok;
    if !ok {
        std::process::exit(1);
    }
    let _ = code;
}

fn submit(state: &Rc<RefCell<State>>, entry: &gtk::PasswordEntry) {
    let pass = entry.text().to_string();
    if pass.is_empty() {
        return;
    }
    let mut stdout = std::io::stdout();
    if writeln!(stdout, "{pass}").is_err() {
        state.borrow_mut().quit(false);
        return;
    }
    let _ = stdout.flush();
    state.borrow_mut().quit(true);
}
