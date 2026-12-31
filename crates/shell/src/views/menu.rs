//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::DesktopStartFolder(name) => vec![
            i(g::FOLDER, tr("Open"), Act::ViewFolder(Some(name.clone()))),
            None,
            bad(g::DELETE, tr("Delete"), Act::RemoveFolder(name.clone())),
        ],
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if st.cfg.search.auto_categories {
                let cur = st
                    .app(id)
                    .map(|a| smooth_core::categories::classify(&smooth_core::categories::AppMeta { id: &a.id, name: &a.name, target: &a.target }, &st.cfg.search.app_categories))
                    .unwrap_or_else(|| "Other".into());
                let lbl = format!("{}: {}", tr("Category"), crate::views::start::category_label(&cur));
                v.push(i(crate::views::start::category_glyph(&cur), &lbl, Act::Open(What::Menu(Menu::StartAppCategories(id.clone())))));
            }
            if let Some(idx) = st.open_start_folder().filter(|idx| st.cfg.bar.start_folders.get(*idx).is_some_and(|f| f.apps.iter().any(|a| a == id))) {
                v.push(i(g::CLOSE, tr("Remove from folder"), Act::StartFolderRemoveApp(idx, id.clone())));
            } else if !st.cfg.bar.start_folders.is_empty() {
                v.push(None);
                for (idx, f) in st.cfg.bar.start_folders.iter().enumerate().take(8) {
                    if !f.apps.iter().any(|a| a == id) {
                        v.push(i(g::FOLDER, &format!("{} {}", tr("Add to"), f.name), Act::StartFolderAddApp(idx, id.clone())));
                    }
                }
            }
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::StartAppCategories(id) => {
            let cur = st
                .app(id)
                .map(|a| smooth_core::categories::classify(&smooth_core::categories::AppMeta { id: &a.id, name: &a.name, target: &a.target }, &st.cfg.search.app_categories))
                .unwrap_or_else(|| "Other".into());
            let mut v: Vec<Option<Item>> = smooth_core::categories::ALL
                .iter()
                .map(|&cat| {
                    let glyph = if cur.eq_ignore_ascii_case(cat) { g::CHECK } else { crate::views::start::category_glyph(cat) };
                    i(glyph, &crate::views::start::category_label(cat), Act::StartAppCategory(id.clone(), Some(cat.into())))
                })
                .collect();
            if st.cfg.search.app_categories.contains_key(id) {
                v.push(None);
                v.push(i(g::RESTART, tr("Reset to automatic"), Act::StartAppCategory(id.clone(), None)));
            }
            v
        }
        Menu::StartFolder(idx) => {
            let mut v = vec![i(g::FOLDER, tr("Open"), Act::Open(What::Menu(Menu::FolderPop(*idx)))), i(g::EDIT, tr("Rename folder"), Act::StartFolderRenameStart(*idx))];
            let len = st.cfg.bar.start_folders.len();
            if len > 1 {
                v.push(None);
                if *idx > 0 {
                    v.push(i(g::PREV, tr("Move left"), Act::StartFolderMove(*idx, -1)));
                }
                if *idx + 1 < len {
                    v.push(i(g::NEXT, tr("Move right"), Act::StartFolderMove(*idx, 1)));
                }
            }
            v.push(None);
            v.push(bad(g::DELETE, tr("Delete folder"), Act::StartFolderDelete(*idx)));
            v
        }
        Menu::StartCategory(cat) => {
            vec![
                i(g::FOLDER, tr("Open"), Act::Open(What::Menu(Menu::CategoryPop(cat.clone())))),
                i(g::HIDE, tr("Hide category"), Act::StartCategoryToggle(cat.clone())),
                i(g::SETTINGS, tr("Manage categories…"), Act::Open(What::Settings(Page::Search))),
            ]
        }
        Menu::FolderPop(_) | Menu::CategoryPop(_) => vec![],
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
            ]);
            v.extend(crate::tools::TOOLS[..crate::tools::IN_MENU].iter().map(|t| i(t.glyph, tr(t.name), Act::Run(t.line.into(), false))));
            v.extend([None, i(g::FOLDER, tr("Files"), Act::Files), i(g::SPEED, tr("Task Manager"), Act::Tasks)]);
            if !st.permanent.active {
                v.push(i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer));
            }
            if !st.permanent.fixed() {
                v.extend([None, i(g::CLOSE, tr("Quit"), Act::Quit)]);
            }
            v
        }
        Menu::Keyboard => st.keyboards.iter().map(|k| i(if k.id == st.keyboard { g::CHECK } else { g::KEYBOARD }, &k.name, Act::Keyboard(k.id))).collect(),
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::HIBERNATE, tr("Hibernate"), Act::Session(Session::Hibernate)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![];
            // Its own menu is out of reach, so at least offer to bring it up.
            if let Some(n) = st.tray.iter().position(|t| t.pin_key == *key && t.stand_in.is_some()) {
                rows.push(i(g::WINDOW, tr("Open"), Act::Tray(n)));
            }
            rows.push(i(glyph, label, super::quick::toggle_pin(key.clone())));
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::RecycleBin => vec![i(g::FOLDER, tr("Open"), Act::Url("shell:RecycleBinFolder".into())), None, bad(g::DELETE, tr("Empty Recycle Bin"), Act::EmptyRecycleBin)],
        Menu::ClipCategory(name) => vec![bad(g::DELETE, tr("Delete category"), Act::ClipCategoryDelete(name.clone()))],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if !st.stash.categories.is_empty() {
                if x.category.is_some() {
                    v.push(i(g::CLOSE, tr("Clear category"), Act::StashCategory(*id, None)));
                }
                for cat in st.stash.categories.iter().take(6) {
                    if x.category.as_deref().is_none_or(|c| !c.eq_ignore_ascii_case(cat)) {
                        v.push(i(g::FOLDER, cat, Act::StashCategory(*id, Some(cat.clone()))));
                    }
                }
                v.push(None);
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

const POP_PAD: f32 = 22.0;
const POP_HEAD: f32 = 44.0;
const POP_TILE_W: f32 = 96.0;
const POP_TILE_H: f32 = 104.0;

fn pop_cols(st: &State) -> usize {
    st.cfg.search.folder_popup_cols.clamp(3, 6) as usize
}
fn pop_apps(st: &State, m: &Menu) -> Vec<String> {
    match m {
        Menu::FolderPop(idx) => st.cfg.bar.start_folders.get(*idx).map_or_else(Vec::new, |f| f.apps.clone()),
        Menu::CategoryPop(cat) => crate::views::start::grouped_categories(st).into_iter().find(|(k, _)| k.eq_ignore_ascii_case(cat)).map_or_else(Vec::new, |(_, v)| v),
        _ => vec![],
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    if matches!(m, Menu::FolderPop(_) | Menu::CategoryPop(_)) {
        let cols = pop_cols(st);
        let apps = pop_apps(st, m);
        let rows = apps.len().div_ceil(cols).clamp(1, 4);
        let w = (cols as f32 * POP_TILE_W + POP_PAD * 2.0).min(ctx.w - 32.0);
        let h = (POP_PAD + POP_HEAD + 18.0 + rows as f32 * POP_TILE_H + POP_PAD).min((ctx.h - 64.0).min(540.0));
        return (w, h);
    }
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let (st, c) = (ui.st, ui.c);
    if matches!(m, Menu::FolderPop(_) | Menu::CategoryPop(_)) {
        let full = ui.p.area();
        // Pure, serene Windows 11-style folder popup: no clutter buttons, no divider lines —
        // just a centered bold title (click directly to rename inline!) floating cleanly over the app grid.
        ui.p.fill_gradient(rect(full.x, full.y, full.w, POP_PAD + POP_HEAD + 14.0), 26.0, &[(0.0, c.accent.alpha(0.07)), (1.0, c.accent.alpha(0.0))], false);
        let mut a = full.inset(POP_PAD, POP_PAD);
        let head = a.cut_top(POP_HEAD);
        let (glyph, title, folder_idx) = match m {
            Menu::FolderPop(idx) => {
                let name = st.cfg.bar.start_folders.get(*idx).map_or_else(String::new, |f| f.name.clone());
                (g::FOLDER, name, Some(*idx))
            }
            Menu::CategoryPop(cat) => (crate::views::start::category_glyph(cat), crate::views::start::category_label(cat), None),
            _ => unreachable!(),
        };
        let apps = pop_apps(st, m);

        if folder_idx.is_some_and(|i| st.start_folder_renaming == Some(i)) {
            let fw = (head.w * 0.72).clamp(180.0, 280.0);
            ui.field(head.center(fw, 36.0), Field::StartFolderRename, tr("Folder name"), None, 15.5);
        } else {
            let tw = (ui.p.measure(&title, 19.0, 600) + 28.0).clamp(96.0, head.w);
            let title_r = head.center(tw, 36.0);
            if let Some(idx) = folder_idx {
                let s = ui.spot(title_r, tr("Rename folder"), 12.0, Act::StartFolderRenameStart(idx));
                s.tip = Some(tr("Rename folder").into());
            }
            ui.center(&title, title_r, 19.0, 600, c.text);
        }

        a.cut_top(12.0);
        if apps.is_empty() {
            ui.empty(a, glyph, tr("Right-click an app to add it to this folder"), "");
        } else {
            let cols = pop_cols(st);
            let total = apps.len().div_ceil(cols).max(1) as f32 * POP_TILE_H;
            ui.out.body = Some((a, total));
        }
        return;
    }
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

pub fn body(ui: &mut Ui, m: &Menu) {
    if !matches!(m, Menu::FolderPop(_) | Menu::CategoryPop(_)) {
        return;
    }
    let st = ui.st;
    let apps = pop_apps(st, m);
    let cols = pop_cols(st);
    let draggable = matches!(m, Menu::FolderPop(_));
    let mut a = ui.p.area();
    for row in apps.chunks(cols) {
        for (id, r) in row.iter().zip(a.cut_top(POP_TILE_H).columns(cols, 0.0)) {
            crate::views::start::draw_popup_tile(ui, r, id, draggable);
        }
    }
}
