#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
//! Нативное системное меню: macOS (NSApp menu bar) и Windows (меню окна).
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu};

pub const ID_OPEN: &str = "open";
pub const ID_SAVE: &str = "save";
pub const ID_COPY: &str = "copy_json";
pub const ID_PASTE: &str = "paste_json";
pub const ID_SVG: &str = "exp_svg";
pub const ID_PNG: &str = "exp_png";
pub const ID_TEX: &str = "exp_tex";
pub const ID_PDF: &str = "exp_pdf";
pub const ID_CLEAR: &str = "clear_lib";
pub const ID_RESET_PARAMS: &str = "reset_params";
pub const ID_LAYERS_ON: &str = "layers_on";
pub const ID_LAYERS_OFF: &str = "layers_off";
pub const ID_RESET_VIEW: &str = "reset_view";
pub const ID_TASKS: &str = "tasks";
pub const ID_PROOF: &str = "proof";
pub const ID_ZIN: &str = "zoom_in";
pub const ID_ZOUT: &str = "zoom_out";
pub const ID_Z100: &str = "zoom_100";
pub const ID_AUTO: &str = "auto";
pub const ID_PREV: &str = "prev";
pub const ID_NEXT: &str = "next";
pub const ID_HELP: &str = "help";
pub const ID_ABOUT: &str = "about";

fn cmd() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::SUPER
    } else {
        Modifiers::CONTROL
    }
}
fn acc(m: Modifiers, c: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(m), c))
}

fn item(id: &str, text: &str, a: Option<Accelerator>) -> MenuItem {
    MenuItem::with_id(MenuId(id.to_string()), text, true, a)
}
fn check(id: &str, text: &str, a: Option<Accelerator>) -> CheckMenuItem {
    CheckMenuItem::with_id(MenuId(id.to_string()), text, true, false, a)
}

pub struct NativeMenu {
    pub root: Menu,
    pub tasks: CheckMenuItem,
    pub proof: CheckMenuItem,
    pub auto: CheckMenuItem,
    pub examples: Submenu,
    pub library: Submenu,
    pub views: Submenu,
    ex_items: Vec<MenuItem>,
    lib_items: Vec<MenuItem>,
    view_items: Vec<MenuItem>,
}

impl NativeMenu {
    pub fn build() -> Self {
        let root = Menu::new();
        let c = cmd();

        // --- меню приложения (только macOS) ---
        #[cfg(target_os = "macos")]
        {
            let app = Submenu::new("EMG", true);
            let _ = app.append_items(&[
                &PredefinedMenuItem::about(Some("О программе EMG"), None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(Some("Скрыть EMG")),
                &PredefinedMenuItem::hide_others(Some("Скрыть остальные")),
                &PredefinedMenuItem::show_all(Some("Показать все")),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(Some("Завершить EMG")),
            ]);
            let _ = root.append(&app);
        }

        // --- Файл ---
        let file = Submenu::new("Файл", true);
        let open = item(ID_OPEN, "Открыть JSON…", acc(c, Code::KeyO));
        let save = item(ID_SAVE, "Сохранить вариант…", acc(c, Code::KeyS));
        let copy = item(
            ID_COPY,
            "Копировать JSON задачи",
            acc(c | Modifiers::SHIFT, Code::KeyC),
        );
        let paste = item(ID_PASTE, "Вставить сцену из буфера", acc(c, Code::KeyV));
        let svg = item(
            ID_SVG,
            "Экспорт чертежа SVG…",
            acc(Modifiers::empty(), Code::KeyE),
        );
        let png = item(
            ID_PNG,
            "Экспорт чертежа PNG…",
            acc(Modifiers::empty(), Code::KeyP),
        );
        let tex = item(ID_TEX, "Экспорт решения TeX…", None);
        let pdf = item(ID_PDF, "Экспорт решения PDF…", None);
        let clear = item(ID_CLEAR, "Очистить мой вариант", None);
        let quit = PredefinedMenuItem::quit(Some("Выход"));
        let _ = file.append_items(&[
            &open,
            &save,
            &PredefinedMenuItem::separator(),
            &copy,
            &paste,
            &PredefinedMenuItem::separator(),
            &svg,
            &png,
            &tex,
            &pdf,
            &PredefinedMenuItem::separator(),
            &clear,
            &PredefinedMenuItem::separator(),
            &quit,
        ]);
        let _ = root.append(&file);

        // --- Правка ---
        let edit = Submenu::new("Правка", true);
        let rp = item(ID_RESET_PARAMS, "Сбросить параметры задачи", None);
        let lon = item(ID_LAYERS_ON, "Показать все слои", None);
        let loff = item(ID_LAYERS_OFF, "Скрыть все слои", None);
        let rv = item(
            ID_RESET_VIEW,
            "Сбросить вид",
            acc(Modifiers::empty(), Code::KeyR),
        );
        let _ = edit.append_items(&[
            &rp,
            &PredefinedMenuItem::separator(),
            &lon,
            &loff,
            &PredefinedMenuItem::separator(),
            &rv,
        ]);
        let _ = root.append(&edit);

        // --- Вид ---
        let view = Submenu::new("Вид", true);
        let tasks = check(
            ID_TASKS,
            "Список задач",
            acc(Modifiers::empty(), Code::KeyL),
        );
        let proof = check(
            ID_PROOF,
            "Режим «Решение»",
            acc(Modifiers::empty(), Code::KeyS),
        );
        let zin = item(ID_ZIN, "Увеличить", acc(Modifiers::empty(), Code::Equal));
        let zout = item(ID_ZOUT, "Уменьшить", acc(Modifiers::empty(), Code::Minus));
        let z100 = item(ID_Z100, "Масштаб 100%", None);
        let auto = check(
            ID_AUTO,
            "Автовращение",
            acc(Modifiers::empty(), Code::Space),
        );
        let views = Submenu::new("Ракурс", true);
        let _ = view.append_items(&[
            &tasks,
            &proof,
            &PredefinedMenuItem::separator(),
            &zin,
            &zout,
            &z100,
            &PredefinedMenuItem::separator(),
            &auto,
            &PredefinedMenuItem::separator(),
            &views,
        ]);
        let _ = root.append(&view);

        // --- Задача ---
        let task = Submenu::new("Задача", true);
        let prev = item(ID_PREV, "Предыдущая", acc(Modifiers::SHIFT, Code::KeyT));
        let next = item(ID_NEXT, "Следующая", acc(Modifiers::empty(), Code::KeyT));
        let examples = Submenu::new("Примеры", true);
        let library = Submenu::new("Мой вариант", true);
        let _ = task.append_items(&[
            &prev,
            &next,
            &PredefinedMenuItem::separator(),
            &examples,
            &library,
        ]);
        let _ = root.append(&task);

        // --- Справка ---
        let help = Submenu::new("Справка", true);
        let hk = item(ID_HELP, "Горячие клавиши", None);
        let ab = item(ID_ABOUT, "О программе", None);
        let _ = help.append_items(&[&hk, &ab]);
        let _ = root.append(&help);

        NativeMenu {
            root,
            tasks,
            proof,
            auto,
            examples,
            library,
            views,
            ex_items: vec![],
            lib_items: vec![],
            view_items: vec![],
        }
    }

    #[cfg(target_os = "macos")]
    pub fn attach_macos(&self) {
        self.root.init_for_nsapp();
    }

    #[cfg(target_os = "windows")]
    pub unsafe fn attach_windows(&self, hwnd: isize) {
        let _ = self.root.init_for_hwnd(hwnd);
    }

    pub fn sync(
        &mut self,
        titles: &[String],
        n_builtin: usize,
        mode3d: bool,
        view_names: &[String],
        show_tasks: bool,
        show_proof: bool,
        auto: bool,
    ) {
        self.tasks.set_checked(show_tasks);
        self.proof.set_checked(show_proof);
        self.auto.set_checked(auto);
        self.auto.set_enabled(mode3d);
        self.views.set_enabled(mode3d && !view_names.is_empty());
        self.library.set_enabled(titles.len() > n_builtin);
        self.examples.set_text(format!("Примеры ({n_builtin})"));
        self.library
            .set_text(format!("Мой вариант ({})", titles.len() - n_builtin));

        for it in self.ex_items.drain(..) {
            let _ = self.examples.remove(&it);
        }
        for it in self.lib_items.drain(..) {
            let _ = self.library.remove(&it);
        }
        for it in self.view_items.drain(..) {
            let _ = self.views.remove(&it);
        }

        for (i, t) in titles.iter().enumerate() {
            let mi = item(&format!("goto:{i}"), t, None);
            if i < n_builtin {
                let _ = self.examples.append(&mi);
                self.ex_items.push(mi);
            } else {
                let _ = self.library.append(&mi);
                self.lib_items.push(mi);
            }
        }
        for (i, n) in view_names.iter().enumerate() {
            let mi = item(&format!("view:{i}"), n, None);
            let _ = self.views.append(&mi);
            self.view_items.push(mi);
        }
    }
}

#[cfg(target_os = "windows")]
pub fn find_hwnd(title: &str) -> Option<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { FindWindowW(std::ptr::null(), w.as_ptr()) } as isize;
    if h == 0 {
        None
    } else {
        Some(h)
    }
}
