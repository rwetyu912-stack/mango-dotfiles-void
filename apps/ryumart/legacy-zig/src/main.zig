const std = @import("std");
const c = @import("c");
const p = @import("parsers.zig");

const Allocator = std.mem.Allocator;
const ArrayList = std.ArrayList;
const Pkg = p.Pkg;
const Update = p.Update;
const Source = p.Source;
const Category = p.Category;

const Page = enum { catalog, aur, installed, instalasi, updates, log, about };
const page_count = 7;

const ActionKind = enum { install, remove, update_one };

const ActionCtx = struct {
    kind: ActionKind,
    source: Source,
    name: []u8,
};

const TaskKind = enum {
    refresh_catalog,
    refresh_installed_repo,
    refresh_installed_aur,
    refresh_updates_repo,
    refresh_updates_aur,
    aur_search,
    install,
    remove,
    update_one,
    update_all_repo,
    update_all_aur,
    clean_lock,
};

const TaskCtx = struct {
    kind: TaskKind,
    seq: u32 = 0,
    name: ?[]u8 = null,
    source: Source = .repo,
    label: []const u8 = "",
};

const ConfirmAction = union(enum) {
    update_all,
    remove: struct { source: Source, name: []u8 },
};

const PkgOp = struct { source: Source, name: []u8 };

const PendingOp = union(enum) {
    install: PkgOp,
    remove: PkgOp,
    update_one: PkgOp,
    update_all,
};

const LockState = enum { none, stale, active };
const pacman_lock_path = "/var/lib/pacman/db.lck";
const sudo_prompt = "RyuMart membutuhkan kata sandi sudo:";

const Importance = enum { none, session_restart, reboot };
const ProgressPhase = enum { idle, prepare, downloading, installing, done, failed };
const ProgressOp = enum { update, install, remove };
const ProgressStatus = enum { pending, downloading, installing, done, failed };

const ProgressItem = struct {
    name: []u8,
    important: Importance = .none,
    status: ProgressStatus = .pending,
    percent: u8 = 0,
    bar: ?*c.GtkWidget = null,
    state_label: ?*c.GtkWidget = null,
};

const TxnKind = enum { install, remove, update_one, update_all };
const TxnStatus = enum { running, done, failed };
const Txn = struct {
    kind: TxnKind,
    name: []u8,
    status: TxnStatus = .running,
    detail: ?[]u8 = null,
};

const App = struct {
    alloc: Allocator,
    window: *c.GtkWidget,
    nav_buttons: [page_count]*c.GtkWidget,
    search_entry: *c.GtkWidget,
    refresh_btn: *c.GtkWidget,
    update_all_btn: *c.GtkWidget,
    counts_label: *c.GtkWidget,
    notice_bar: *c.GtkWidget,
    notice_label: *c.GtkWidget,
    progress_card: *c.GtkWidget,
    progress_title: *c.GtkWidget,
    progress_pct: *c.GtkWidget,
    progress_bar: *c.GtkWidget,
    progress_status: *c.GtkWidget,
    progress_scroll: *c.GtkWidget,
    progress_list: *c.GtkWidget,
    page_title: *c.GtkWidget,
    page_subtitle: *c.GtkWidget,
    chips_flow: *c.GtkWidget,
    chip_buttons: [p.categories.len]*c.GtkWidget,
    list_scroll: *c.GtkWidget,
    status_label: *c.GtkWidget,

    page: Page = .catalog,
    category: Category = .all,
    query_buf: [256]u8 = undefined,
    query_len: usize = 0,
    aur_timer_id: c_uint = 0,
    aur_seq: u32 = 0,
    aur_loading: bool = false,
    aur_error: ?[]u8 = null,

    repo_pkgs: ArrayList(Pkg) = .empty,
    aur_pkgs: ArrayList(Pkg) = .empty,
    installed_repo: ArrayList(Pkg) = .empty,
    installed_aur: ArrayList(Pkg) = .empty,
    updates_repo: ArrayList(Update) = .empty,
    updates_aur: ArrayList(Update) = .empty,
    installed_map: std.StringHashMap(Source),

    pending_refresh: u32 = 0,
    busy: bool = false,
    pending_update_aur: bool = false,
    logs: ArrayList([]u8) = .empty,
    action_ctxs: ArrayList(*ActionCtx) = .empty,
    confirm_win: ?*c.GtkWidget = null,
    pending_confirm: ?ConfirmAction = null,
    pending_after_lock: ?PendingOp = null,

    progress_items: ArrayList(ProgressItem) = .empty,
    progress_phase: ProgressPhase = .idle,
    progress_op: ProgressOp = .update,
    progress_total: usize = 0,
    progress_percent: u8 = 0,
    progress_line: ArrayList(u8) = .empty,
    progress_in_pkg_list: bool = false,
    txns: ArrayList(Txn) = .empty,
    active_txn: ?usize = null,
    restart_required: bool = false,
    restart_reboot: bool = false,
    restart_reasons: ArrayList([]u8) = .empty,

    fn query(self: *const App) []const u8 {
        return self.query_buf[0..self.query_len];
    }

    fn isRefreshing(self: *const App) bool {
        return self.pending_refresh > 0;
    }

    fn isLocked(self: *const App) bool {
        return self.busy or self.isRefreshing();
    }
};

var g_app: ?*App = null;
var g_start_page: ?Page = null;
var g_start_query: ?[]const u8 = null;

const css =
    \\* { font-family: "JetBrainsMono Nerd Font", "Noto Sans", sans-serif; font-size: 13px; }
    \\window, .root { background-color: #202030; color: #A6ADC8; }
    \\.sidebar { background-color: #1B1D2E; border-right: 1px solid #46485A; padding: 14px 10px; }
    \\.brand { font-size: 19px; font-weight: 700; color: #E8C07D; padding: 4px 8px 12px 8px; }
    \\.brand-sub { font-size: 11px; color: #A6ADC8; padding: 0 8px 12px 8px; }
    \\.nav-btn { background-image: none; background-color: transparent; color: #A6ADC8; border: 1px solid transparent; border-radius: 5px; padding: 9px 12px; min-height: 0; box-shadow: none; font-weight: 500; }
    \\.nav-btn:hover { background-image: none; background-color: #2A2A3E; color: #CDD6F4; }
    \\.nav-btn.active { background-image: none; background-color: #2A2A3E; color: #E8C07D; border-color: #46485A; }
    \\.sidebar-sep { background-color: #46485A; min-height: 1px; margin: 6px 0; }
    \\.counts { color: #A6ADC8; font-size: 11px; padding: 8px 6px; }
    \\.side-foot { color: #A6ADC8; font-size: 11px; padding: 2px 6px; }
    \\.content-area { background-color: #202030; }
    \\.topbar { background-color: #202030; border-bottom: 1px solid #46485A; padding: 10px 14px; }
    \\.topbar entry, .topbar searchentry { background-image: none; background-color: #1B1D2E; color: #CDD6F4; border: 1px solid #46485A; border-radius: 5px; padding: 7px 10px; min-height: 0; }
    \\.topbar entry:focus, .topbar entry:focus-within, .topbar searchentry:focus, .topbar searchentry:focus-within { border-color: #E8C07D; outline: none; box-shadow: none; }
    \\.topbar entry placeholder, .topbar entry image { color: #A6ADC8; }
    \\button { border-radius: 4px; padding: 6px 11px; min-height: 0; box-shadow: none; background-image: none; border: 1px solid #46485A; background-color: #2A2A3E; color: #CDD6F4; font-weight: 500; }
    \\button:hover { background-image: none; background-color: #34354D; }
    \\button:disabled { background-image: none; background-color: #202030; color: #A6ADC8; border-color: #46485A; }
    \\.topbar button.suggested-action, button.suggested { background-image: none; background-color: #E8C07D; color: #202030; border-color: #E8C07D; font-weight: 700; }
    \\.topbar button.suggested-action:hover, button.suggested:hover { background-image: none; background-color: #F0CE91; border-color: #F0CE91; }
    \\.topbar button.suggested-action:disabled { background-image: none; background-color: #2A2A3E; color: #A6ADC8; border-color: #46485A; }
    \\button.danger { background-image: none; background-color: #3A2530; color: #FAB387; border-color: #6E443A; }
    \\button.danger:hover { background-image: none; background-color: #46303A; }
    \\.notice { background-color: #2A2A3E; border: 1px solid #E8C07D; border-radius: 5px; margin: 10px 14px 0 14px; padding: 9px 12px; color: #F0D9A0; }
    \\.page-head { padding: 14px 14px 6px 14px; }
    \\.page-title { font-size: 18px; font-weight: 700; color: #CDD6F4; }
    \\.page-sub { font-size: 12px; color: #A6ADC8; }
    \\.chips-flow { background: transparent; padding: 8px 14px 4px 14px; }
    \\flowboxchild { padding: 0; margin: 0; background: transparent; border: none; outline: none; min-width: 0; min-height: 0; }
    \\button.chip { background-image: none; background-color: #2A2A3E; color: #A6ADC8; border: 1px solid #46485A; border-radius: 5px; padding: 5px 10px; font-size: 12px; font-weight: 500; }
    \\button.chip:hover { background-image: none; color: #CDD6F4; background-color: #34354D; }
    \\button.chip.active { background-color: #E8C07D; background-image: none; color: #202030; border-color: #E8C07D; font-weight: 700; }
    \\.rows-scroll { background: transparent; border: none; }
    \\.rows-box { padding: 4px 14px 12px 14px; }
    \\.pkg-row { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 5px; padding: 9px 11px; }
    \\.pkg-row:hover { border-color: #5A5E75; background-color: #2E2F45; }
    \\.badge { border-radius: 3px; padding: 2px 7px; font-size: 10px; font-weight: 700; background-color: #1B1D2E; color: #A6ADC8; border: 1px solid #46485A; }
    \\.badge.repo { color: #A0CAFD; border-color: #465A78; }
    \\.badge.aur { color: #E8C07D; border-color: #6E5A32; }
    \\.badge.installed { color: #A6C8A0; border-color: #3C5A3A; }
    \\.badge.important { color: #FAB387; border-color: #6E443A; }
    \\.pkg-name { font-size: 14px; font-weight: 700; color: #CDD6F4; }
    \\.pkg-ver { font-size: 11px; color: #A6ADC8; }
    \\.pkg-desc { font-size: 12px; color: #A6ADC8; }
    \\.empty-box { padding: 42px 20px; color: #A6ADC8; }
    \\.empty-title { font-size: 15px; font-weight: 700; color: #CDD6F4; }
    \\.status { background-color: #1B1D2E; border-top: 1px solid #46485A; padding: 6px 14px; color: #A6ADC8; font-size: 11px; }
    \\.log-line { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 4px; padding: 7px 10px; font-size: 12px; color: #A6ADC8; }
    \\.about-card { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 6px; padding: 18px; }
    \\.about-title { font-size: 20px; font-weight: 700; color: #E8C07D; }
    \\.dialog-win { background-color: #202030; color: #A6ADC8; }
    \\.dialog-title { font-size: 16px; font-weight: 700; color: #CDD6F4; }
    \\.dialog-msg { color: #A6ADC8; }
    \\.update-warn { background-color: #2A2A3E; border: 1px solid #E8C07D; border-radius: 5px; padding: 9px 12px; color: #F0D9A0; font-size: 12px; }
    \\.progress-card { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 6px; margin: 10px 14px 0 14px; padding: 10px 12px; }
    \\.progress-title { font-size: 14px; font-weight: 700; color: #CDD6F4; }
    \\.progress-pct { font-size: 13px; font-weight: 700; color: #E8C07D; }
    \\.progress-status { font-size: 12px; color: #A6ADC8; }
    \\.progress-row { padding: 1px 0; min-height: 20px; }
    \\.progress-name { font-size: 12px; color: #CDD6F4; }
    \\.progress-state { font-size: 11px; color: #A6ADC8; }
    \\.progress-scroll { background: transparent; border: none; }
    \\progressbar { min-height: 8px; }
    \\progressbar trough { background-image: none; background-color: #1B1D2E; border: 1px solid #46485A; border-radius: 4px; min-height: 8px; }
    \\progressbar progress { background-image: none; background-color: #E8C07D; border-radius: 4px; min-height: 8px; }
    \\progressbar.important progress { background-color: #FAB387; }
    \\.progress-item { min-height: 8px; }
    \\.progress-item.important progress { background-color: #FAB387; }
;

fn cstr(text: []const u8) [:0]u8 {
    return std.heap.c_allocator.dupeSentinel(u8, text, 0) catch std.heap.c_allocator.dupeSentinel(u8, "", 0) catch unreachable;
}

fn addClass(widget: *c.GtkWidget, class_name: []const u8) void {
    const z = cstr(class_name);
    defer std.heap.c_allocator.free(z);
    c.gtk_widget_add_css_class(widget, z.ptr);
}

fn removeClass(widget: *c.GtkWidget, class_name: []const u8) void {
    const z = cstr(class_name);
    defer std.heap.c_allocator.free(z);
    c.gtk_widget_remove_css_class(widget, z.ptr);
}

fn makeLabel(text: []const u8, class_name: ?[]const u8) *c.GtkWidget {
    const z = cstr(text);
    defer std.heap.c_allocator.free(z);
    const w = c.gtk_label_new(z.ptr);
    if (class_name) |cl| addClass(w, cl);
    return w;
}

fn setLabelText(widget: *c.GtkWidget, text: []const u8) void {
    const z = cstr(text);
    defer std.heap.c_allocator.free(z);
    c.gtk_label_set_text(@ptrCast(widget), z.ptr);
}

fn setButtonLabel(widget: *c.GtkWidget, text: []const u8) void {
    const z = cstr(text);
    defer std.heap.c_allocator.free(z);
    c.gtk_button_set_label(@ptrCast(widget), z.ptr);
}

fn makeButton(text: []const u8, class_name: ?[]const u8) *c.GtkWidget {
    const z = cstr(text);
    defer std.heap.c_allocator.free(z);
    const w = c.gtk_button_new_with_label(z.ptr);
    if (class_name) |cl| addClass(w, cl);
    return w;
}

fn makeBox(orientation: c.GtkOrientation, spacing: c_int, class_name: ?[]const u8) *c.GtkWidget {
    const w = c.gtk_box_new(orientation, spacing);
    if (class_name) |cl| addClass(w, cl);
    return w;
}

fn setMargins(widget: *c.GtkWidget, top: c_int, bottom: c_int, start: c_int, end: c_int) void {
    c.gtk_widget_set_margin_top(widget, top);
    c.gtk_widget_set_margin_bottom(widget, bottom);
    c.gtk_widget_set_margin_start(widget, start);
    c.gtk_widget_set_margin_end(widget, end);
}

fn connectClicked(widget: *c.GtkWidget, cb: *const fn (?*c.GtkButton, ?*anyopaque) callconv(.c) void, data: ?*anyopaque) void {
    _ = c.g_signal_connect_data(@ptrCast(widget), "clicked", @ptrCast(cb), data, null, 0);
}

fn app() *App {
    return g_app orelse @panic("app belum siap");
}

fn freeTxn(a: *App, t: Txn) void {
    a.alloc.free(t.name);
    if (t.detail) |d| a.alloc.free(d);
}

fn txnStart(a: *App, kind: TxnKind, name: []const u8) void {
    if (a.txns.items.len >= 60) {
        const old = a.txns.orderedRemove(0);
        freeTxn(a, old);
        if (a.active_txn) |idx| a.active_txn = if (idx == 0) null else idx - 1;
    }
    const dup = a.alloc.dupe(u8, name) catch return;
    const idx = a.txns.items.len;
    a.txns.append(a.alloc, .{ .kind = kind, .name = dup }) catch {
        a.alloc.free(dup);
        return;
    };
    a.active_txn = idx;
}

fn txnFinish(a: *App, status: TxnStatus, detail: []const u8) void {
    const idx = a.active_txn orelse return;
    a.active_txn = null;
    if (idx >= a.txns.items.len) return;
    const t = &a.txns.items[idx];
    t.status = status;
    if (t.detail) |d| {
        a.alloc.free(d);
        t.detail = null;
    }
    if (detail.len > 0) t.detail = a.alloc.dupe(u8, detail) catch null;
}

fn txnKindText(kind: TxnKind) []const u8 {
    return switch (kind) {
        .install => "Install",
        .remove => "Hapus",
        .update_one => "Update",
        .update_all => "Update Semua",
    };
}

fn txnStatusText(status: TxnStatus) []const u8 {
    return switch (status) {
        .running => "BERJALAN",
        .done => "SELESAI",
        .failed => "GAGAL",
    };
}

fn txnStatusClass(status: TxnStatus) []const u8 {
    return switch (status) {
        .running => "repo",
        .done => "installed",
        .failed => "important",
    };
}

fn logAdd(a: *App, level: []const u8, text: []const u8) void {
    const line = std.fmt.allocPrint(a.alloc, "[{s}] {s}", .{ level, text }) catch return;
    if (a.logs.items.len >= 250) {
        const old = a.logs.orderedRemove(0);
        a.alloc.free(old);
    }
    a.logs.append(a.alloc, line) catch {
        a.alloc.free(line);
    };
}

fn setNotice(a: *App, text: []const u8) void {
    if (text.len == 0) {
        c.gtk_widget_set_visible(a.notice_bar, 0);
        setLabelText(a.notice_label, "");
        return;
    }
    setLabelText(a.notice_label, text);
    c.gtk_widget_set_visible(a.notice_bar, 1);
}

fn setStatus(a: *App, text: []const u8) void {
    setLabelText(a.status_label, text);
}

fn isKernelPkg(name: []const u8) bool {
    if (std.mem.eql(u8, name, "linux")) return true;
    if (!std.mem.startsWith(u8, name, "linux-")) return false;
    const skip = [_][]const u8{
        "linux-headers", "linux-tools", "linux-docs", "linux-man", "linux-api-headers",
    };
    for (skip) |s| {
        if (std.mem.startsWith(u8, name, s)) return false;
    }
    return true;
}

fn packageImportance(name: []const u8) Importance {
    if (isKernelPkg(name)) return .reboot;
    const reboot_exact = [_][]const u8{ "amd-ucode", "intel-ucode", "glibc", "polkit", "shadow", "util-linux", "pam" };
    for (reboot_exact) |n| {
        if (std.mem.eql(u8, name, n)) return .reboot;
    }
    const reboot_prefix = [_][]const u8{ "systemd", "dbus" };
    for (reboot_prefix) |pre| {
        if (std.mem.startsWith(u8, name, pre)) return .reboot;
    }
    if (std.mem.startsWith(u8, name, "nvidia")) return .session_restart;
    if (std.mem.eql(u8, name, "mesa")) return .session_restart;
    const session_prefix = [_][]const u8{ "mesa-", "vulkan-", "xf86-video-" };
    for (session_prefix) |pre| {
        if (std.mem.startsWith(u8, name, pre)) return .session_restart;
    }
    return .none;
}

fn clearRestartState(a: *App) void {
    for (a.restart_reasons.items) |r| a.alloc.free(r);
    a.restart_reasons.clearRetainingCapacity();
    a.restart_required = false;
    a.restart_reboot = false;
}

fn noteImportant(a: *App, name: []const u8) void {
    const imp = packageImportance(name);
    if (imp == .none) return;
    for (a.restart_reasons.items) |r| {
        if (std.mem.eql(u8, r, name)) return;
    }
    const dup = a.alloc.dupe(u8, name) catch return;
    a.restart_reasons.append(a.alloc, dup) catch {
        a.alloc.free(dup);
        return;
    };
    a.restart_required = true;
    if (imp == .reboot) a.restart_reboot = true;
}

fn joinRestartReasons(a: *App, sep: []const u8) ?[]u8 {
    if (a.restart_reasons.items.len == 0) return null;
    var total: usize = 0;
    for (a.restart_reasons.items, 0..) |r, i| {
        total += r.len;
        if (i + 1 < a.restart_reasons.items.len) total += sep.len;
    }
    const buf = a.alloc.alloc(u8, total) catch return null;
    var off: usize = 0;
    for (a.restart_reasons.items, 0..) |r, i| {
        @memcpy(buf[off .. off + r.len], r);
        off += r.len;
        if (i + 1 < a.restart_reasons.items.len) {
            @memcpy(buf[off .. off + sep.len], sep);
            off += sep.len;
        }
    }
    return buf;
}

fn restartWarningMessage(a: *App) ?[]u8 {
    if (!a.restart_required) return null;
    const names = joinRestartReasons(a, ", ") orelse return null;
    defer a.alloc.free(names);
    const what = if (a.restart_reboot)
        "Restart sistem disarankan"
    else
        "Restart sesi grafis disarankan (logout/login)";
    return std.fmt.allocPrint(a.alloc, "{s} karena paket penting baru saja diperbarui: {s}. Simpan pekerjaan lalu restart.", .{ what, names }) catch null;
}

fn collectImportantUpdates(a: *App) ?[]u8 {
    var names: ArrayList([]const u8) = .empty;
    defer names.deinit(a.alloc);
    for (a.updates_repo.items) |u| {
        if (packageImportance(u.name) != .none) names.append(a.alloc, u.name) catch {};
    }
    for (a.updates_aur.items) |u| {
        if (packageImportance(u.name) != .none) names.append(a.alloc, u.name) catch {};
    }
    if (names.items.len == 0) return null;
    var total: usize = 0;
    for (names.items, 0..) |n, i| {
        total += n.len;
        if (i + 1 < names.items.len) total += 2;
    }
    const buf = a.alloc.alloc(u8, total) catch return null;
    var off: usize = 0;
    for (names.items, 0..) |n, i| {
        @memcpy(buf[off .. off + n.len], n);
        off += n.len;
        if (i + 1 < names.items.len) {
            buf[off] = ',';
            buf[off + 1] = ' ';
            off += 2;
        }
    }
    return buf;
}

fn clearProgressItems(a: *App) void {
    for (a.progress_items.items) |it| a.alloc.free(it.name);
    a.progress_items.clearRetainingCapacity();
}

fn progressRowStatusText(a: *App, idx: usize, buf: []u8) []const u8 {
    const it = &a.progress_items.items[idx];
    return switch (it.status) {
        .pending => "Menunggu",
        .downloading => std.fmt.bufPrint(buf, "Mengunduh {d}%", .{it.percent}) catch "Mengunduh",
        .installing => if (a.progress_op == .remove) "Menghapus..." else "Memasang...",
        .done => "Selesai",
        .failed => "Gagal",
    };
}

fn refreshProgressRow(a: *App, idx: usize) void {
    if (idx >= a.progress_items.items.len) return;
    const it = &a.progress_items.items[idx];
    const frac: f64 = switch (it.status) {
        .pending => 0.0,
        .downloading => @as(f64, @floatFromInt(it.percent)) / 100.0,
        .installing => 0.5,
        .done => 1.0,
        .failed => 0.0,
    };
    if (it.bar) |bar| c.gtk_progress_bar_set_fraction(@ptrCast(bar), frac);
    if (it.state_label) |lbl| {
        var buf: [48]u8 = undefined;
        setLabelText(lbl, progressRowStatusText(a, idx, &buf));
    }
}

fn createProgressRow(a: *App, idx: usize) void {
    if (idx >= a.progress_items.items.len) return;
    const row = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 8, "progress-row");
    const it = &a.progress_items.items[idx];
    if (it.important != .none) {
        const txt = if (it.important == .reboot) "RESTART" else "PENTING";
        boxAppend(row, makeBadge(txt, "important"));
    } else {
        const spacer = makeBox(c.GTK_ORIENTATION_VERTICAL, 0, null);
        c.gtk_widget_set_size_request(spacer, 58, -1);
        boxAppend(row, spacer);
    }
    const nl = makeLabel(it.name, "progress-name");
    c.gtk_label_set_xalign(@ptrCast(nl), 0.0);
    c.gtk_label_set_ellipsize(@ptrCast(nl), c.PANGO_ELLIPSIZE_END);
    c.gtk_label_set_max_width_chars(@ptrCast(nl), 18);
    c.gtk_widget_set_size_request(nl, 118, -1);
    boxAppend(row, nl);
    const bar = c.gtk_progress_bar_new();
    addClass(bar, "progress-item");
    if (it.important != .none) addClass(bar, "important");
    c.gtk_progress_bar_set_show_text(@ptrCast(bar), 0);
    c.gtk_widget_set_hexpand(bar, 1);
    c.gtk_widget_set_size_request(bar, 60, -1);
    c.gtk_widget_set_valign(bar, c.GTK_ALIGN_CENTER);
    boxAppend(row, bar);
    const st = makeLabel("Menunggu", "progress-state");
    c.gtk_label_set_xalign(@ptrCast(st), 1.0);
    c.gtk_label_set_ellipsize(@ptrCast(st), c.PANGO_ELLIPSIZE_END);
    c.gtk_label_set_max_width_chars(@ptrCast(st), 13);
    c.gtk_widget_set_size_request(st, 88, -1);
    boxAppend(row, st);
    boxAppend(a.progress_list, row);
    a.progress_items.items[idx].bar = bar;
    a.progress_items.items[idx].state_label = st;
    refreshProgressRow(a, idx);
}

fn findProgressIndex(a: *App, name: []const u8) ?usize {
    for (a.progress_items.items, 0..) |it, i| {
        if (std.mem.eql(u8, it.name, name)) return i;
    }
    return null;
}

fn ensureProgressItem(a: *App, name: []const u8) ?usize {
    if (findProgressIndex(a, name)) |idx| return idx;
    const dup = a.alloc.dupe(u8, name) catch return null;
    const idx = a.progress_items.items.len;
    a.progress_items.append(a.alloc, .{ .name = dup, .important = packageImportance(name) }) catch {
        a.alloc.free(dup);
        return null;
    };
    createProgressRow(a, idx);
    return idx;
}

fn progressUpdateHeader(a: *App) void {
    const total = @max(a.progress_total, a.progress_items.items.len);
    var done: usize = 0;
    var installing: usize = 0;
    var dl_sum: f64 = 0;
    for (a.progress_items.items) |it| {
        switch (it.status) {
            .done => done += 1,
            .installing => installing += 1,
            .downloading => dl_sum += @as(f64, @floatFromInt(it.percent)) / 100.0,
            else => {},
        }
    }
    var frac: f64 = 0;
    var status_buf: [96]u8 = undefined;
    var status_text: []const u8 = "Menyiapkan transaksi...";
    var title_text: []const u8 = "Memperbarui paket";
    switch (a.progress_phase) {
        .idle => {
            frac = 0;
            status_text = "Siap.";
            title_text = "Update paket";
        },
        .prepare => {
            frac = 0.02;
            status_text = "Menyiapkan daftar paket...";
            title_text = switch (a.progress_op) {
                .update => "Menyiapkan update",
                .install => "Menyiapkan instalasi",
                .remove => "Menyiapkan penghapusan",
            };
        },
        .downloading => {
            const denom: f64 = @floatFromInt(if (total > 0) total else 1);
            frac = 0.5 * (dl_sum / denom);
            if (a.progress_op == .remove) {
                status_text = std.fmt.bufPrint(&status_buf, "Memproses paket... ({d} paket)", .{total}) catch "Memproses paket...";
                title_text = "Menghapus paket";
            } else {
                status_text = std.fmt.bufPrint(&status_buf, "Mengunduh paket... ({d} paket)", .{total}) catch "Mengunduh paket...";
                title_text = "Mengunduh paket";
            }
        },
        .installing => {
            const denom: f64 = @floatFromInt(if (total > 0) total else 1);
            const partial: f64 = @floatFromInt(installing);
            frac = 0.5 + 0.5 * ((@as(f64, @floatFromInt(done)) + partial * 0.5) / denom);
            const cur = @min(done + installing, total);
            if (a.progress_op == .remove) {
                status_text = std.fmt.bufPrint(&status_buf, "Menghapus paket ({d}/{d})...", .{ cur, total }) catch "Menghapus paket...";
                title_text = "Menghapus paket";
            } else {
                status_text = std.fmt.bufPrint(&status_buf, "Memasang paket ({d}/{d})...", .{ cur, total }) catch "Memasang paket...";
                title_text = if (a.progress_op == .install) "Memasang paket" else "Memasang update";
            }
        },
        .done => {
            frac = 1.0;
            status_text = "Selesai.";
            title_text = switch (a.progress_op) {
                .update => "Update selesai",
                .install => "Instalasi selesai",
                .remove => "Penghapusan selesai",
            };
        },
        .failed => {
            frac = @as(f64, @floatFromInt(a.progress_percent)) / 100.0;
            status_text = "Gagal.";
            title_text = switch (a.progress_op) {
                .update => "Update gagal",
                .install => "Instalasi gagal",
                .remove => "Penghapusan gagal",
            };
        },
    }
    if (frac < 0) frac = 0;
    if (frac > 1) frac = 1;
    a.progress_percent = @intFromFloat(@round(frac * 100.0));
    c.gtk_progress_bar_set_fraction(@ptrCast(a.progress_bar), frac);
    setLabelText(a.progress_title, title_text);
    var pbuf: [16]u8 = undefined;
    setLabelText(a.progress_pct, std.fmt.bufPrint(&pbuf, "{d}%", .{a.progress_percent}) catch "0%");
    setLabelText(a.progress_status, status_text);
}

fn progressReset(a: *App, op: ProgressOp) void {
    clearProgressItems(a);
    a.progress_line.clearRetainingCapacity();
    a.progress_in_pkg_list = false;
    a.progress_total = 0;
    a.progress_percent = 0;
    a.progress_op = op;
    a.progress_phase = .prepare;
    const new_box = makeBox(c.GTK_ORIENTATION_VERTICAL, 4, "progress-list");
    c.gtk_scrolled_window_set_child(@ptrCast(a.progress_scroll), new_box);
    a.progress_list = new_box;
}

fn progressBeginSingle(a: *App, op: ProgressOp, name: []const u8) void {
    progressReset(a, op);
    _ = ensureProgressItem(a, name);
    a.progress_total = a.progress_items.items.len;
    c.gtk_widget_set_visible(a.progress_card, 1);
    progressUpdateHeader(a);
}

fn progressBegin(a: *App, is_aur: bool) void {
    progressReset(a, .update);
    const updates = if (is_aur) a.updates_aur.items else a.updates_repo.items;
    for (updates) |u| {
        const dup = a.alloc.dupe(u8, u.name) catch continue;
        const idx = a.progress_items.items.len;
        a.progress_items.append(a.alloc, .{ .name = dup, .important = packageImportance(u.name) }) catch {
            a.alloc.free(dup);
            continue;
        };
        createProgressRow(a, idx);
    }
    a.progress_total = a.progress_items.items.len;
    c.gtk_widget_set_visible(a.progress_card, 1);
    progressUpdateHeader(a);
}

fn progressFinish(a: *App, ok: bool) void {
    progressFlushLine(a);
    var any_finished = false;
    for (a.progress_items.items, 0..) |*it, i| {
        if (ok) {
            it.status = .done;
            it.percent = 100;
            any_finished = true;
            if (it.important != .none and a.progress_op != .remove) noteImportant(a, it.name);
        } else if (it.status != .done) {
            it.status = .failed;
        } else {
            any_finished = true;
        }
        refreshProgressRow(a, i);
    }
    if (!ok and !any_finished) a.progress_percent = 0;
    a.progress_phase = if (ok) .done else .failed;
    progressUpdateHeader(a);
    a.progress_in_pkg_list = false;
}

fn pkgNameFromSpec(spec: []const u8) ?[]const u8 {
    var dashes: usize = 0;
    var i: usize = spec.len;
    while (i > 0) : (i -= 1) {
        if (spec[i - 1] == '-') {
            dashes += 1;
            if (dashes == 3) return spec[0 .. i - 1];
        }
    }
    return null;
}

fn trailingPercent(line: []const u8) ?u8 {
    const pct_pos = std.mem.lastIndexOfScalar(u8, line, '%') orelse return null;
    if (pct_pos == 0) return null;
    var start = pct_pos;
    while (start > 0) {
        const ch = line[start - 1];
        if ((ch >= '0' and ch <= '9') or ch == '.') start -= 1 else break;
    }
    if (start == pct_pos) return null;
    const num = std.fmt.parseFloat(f64, line[start..pct_pos]) catch return null;
    if (!(num >= 0)) return null;
    const clamped = @min(num, 100.0);
    return @intFromFloat(@round(clamped));
}

fn parsePkgSpecs(a: *App, text: []const u8) void {
    var it = std.mem.tokenizeAny(u8, text, " \t\r");
    while (it.next()) |tok| {
        const nm = pkgNameFromSpec(tok) orelse continue;
        if (nm.len == 0) continue;
        _ = ensureProgressItem(a, nm);
    }
}

fn progressEnterInstalling(a: *App) void {
    if (a.progress_phase == .installing) return;
    a.progress_phase = .installing;
    for (a.progress_items.items, 0..) |*it, i| {
        if (it.status == .downloading or it.status == .pending) {
            it.status = .pending;
            it.percent = 0;
            refreshProgressRow(a, i);
        }
    }
}

fn tryParseInstallLine(a: *App, line: []const u8) bool {
    if (line.len < 4 or line[0] != '(') return false;
    const close = std.mem.indexOfScalar(u8, line, ')') orelse return false;
    const inside = std.mem.trim(u8, line[1..close], " ");
    const slash = std.mem.indexOfScalar(u8, inside, '/') orelse return false;
    const cur_s = std.mem.trim(u8, inside[0..slash], " ");
    const tot_s = std.mem.trim(u8, inside[slash + 1 ..], " ");
    const cur = std.fmt.parseInt(usize, cur_s, 10) catch return false;
    const tot = std.fmt.parseInt(usize, tot_s, 10) catch return false;
    _ = cur;
    var rest = std.mem.trim(u8, line[close + 1 ..], " \t");
    const verbs = [_][]const u8{ "upgrading", "installing", "reinstalling", "downgrading", "removing" };
    var verb_len: usize = 0;
    for (verbs) |v| {
        if (std.mem.startsWith(u8, rest, v) and (rest.len == v.len or rest[v.len] == ' ')) {
            verb_len = v.len;
            break;
        }
    }
    if (verb_len == 0) return false;
    rest = std.mem.trim(u8, rest[verb_len..], " \t");
    const sp = std.mem.indexOfAny(u8, rest, " \t") orelse rest.len;
    const name = rest[0..sp];
    if (name.len == 0) return false;
    progressEnterInstalling(a);
    if (tot > 0 and tot > a.progress_total) a.progress_total = tot;
    for (a.progress_items.items, 0..) |it, i| {
        if (it.status == .installing) {
            a.progress_items.items[i].status = .done;
            a.progress_items.items[i].percent = 100;
            refreshProgressRow(a, i);
        }
    }
    const idx = ensureProgressItem(a, name) orelse return true;
    a.progress_items.items[idx].status = .installing;
    a.progress_items.items[idx].percent = 50;
    if (a.progress_op != .remove) noteImportant(a, name);
    refreshProgressRow(a, idx);
    progressUpdateHeader(a);
    return true;
}

fn tryParseDownloadLine(a: *App, line: []const u8) bool {
    if (line.len < 4) return false;
    const pct = trailingPercent(line) orelse return false;
    const sp = std.mem.indexOfAny(u8, line, " \t") orelse return false;
    const token = line[0..sp];
    if (token.len < 3 or std.mem.indexOfScalar(u8, token, ':') != null) return false;
    var idx: ?usize = null;
    for (a.progress_items.items, 0..) |it, i| {
        if (token.len > it.name.len and std.mem.startsWith(u8, token, it.name) and token[it.name.len] == '-') {
            idx = i;
            break;
        }
    }
    if (idx == null) {
        const nm = pkgNameFromSpec(token) orelse return false;
        if (nm.len == 0) return false;
        idx = ensureProgressItem(a, nm) orelse return false;
    }
    const i = idx orelse return false;
    if (i >= a.progress_items.items.len) return false;
    if (a.progress_phase == .prepare) a.progress_phase = .downloading;
    if (a.progress_items.items[i].status != .done) {
        a.progress_items.items[i].status = .downloading;
        if (pct > a.progress_items.items[i].percent) a.progress_items.items[i].percent = pct;
        if (pct >= 100) a.progress_items.items[i].percent = 100;
        refreshProgressRow(a, i);
        progressUpdateHeader(a);
    }
    return true;
}

fn handleProgressLine(a: *App, raw_line: []const u8) void {
    var clean_buf: [1024]u8 = undefined;
    var clen: usize = 0;
    var i: usize = 0;
    while (i < raw_line.len and clen < clean_buf.len - 1) {
        if (raw_line[i] == 0x1b) {
            i += 1;
            if (i < raw_line.len and raw_line[i] == '[') {
                i += 1;
                while (i < raw_line.len and !(raw_line[i] >= '@' and raw_line[i] <= '~')) i += 1;
                if (i < raw_line.len) i += 1;
            }
            continue;
        }
        clean_buf[clen] = raw_line[i];
        clen += 1;
        i += 1;
    }
    const line = std.mem.trim(u8, clean_buf[0..clen], " \t\r\n");
    if (line.len == 0) {
        a.progress_in_pkg_list = false;
        return;
    }
    if (tryParseInstallLine(a, line)) {
        a.progress_in_pkg_list = false;
        return;
    }
    if (std.mem.startsWith(u8, line, "Packages (")) {
        if (std.mem.indexOfScalar(u8, line, ')')) |close| {
            const cnt_s = std.mem.trim(u8, line["Packages (".len..close], " ");
            if (std.fmt.parseInt(usize, cnt_s, 10)) |n| {
                if (n > a.progress_total) a.progress_total = n;
            } else |_| {}
            parsePkgSpecs(a, line[close + 1 ..]);
            a.progress_in_pkg_list = true;
            progressUpdateHeader(a);
        }
        return;
    }
    if (std.mem.indexOf(u8, line, "Retrieving packages") != null) {
        a.progress_phase = .downloading;
        a.progress_in_pkg_list = false;
        progressUpdateHeader(a);
        return;
    }
    if (std.mem.indexOf(u8, line, "Processing package changes") != null) {
        progressEnterInstalling(a);
        a.progress_in_pkg_list = false;
        progressUpdateHeader(a);
        return;
    }
    if (std.mem.indexOf(u8, line, "Running post-transaction hooks") != null) {
        setLabelText(a.progress_status, "Menjalankan post-transaction hooks...");
        a.progress_in_pkg_list = false;
        return;
    }
    if (a.progress_in_pkg_list) {
        if (std.mem.indexOfScalar(u8, line, ':') != null or std.mem.startsWith(u8, line, "::")) {
            a.progress_in_pkg_list = false;
        } else {
            parsePkgSpecs(a, line);
            return;
        }
    }
    _ = tryParseDownloadLine(a, line);
}

fn progressFeed(a: *App, chunk: []const u8) void {
    for (chunk) |ch| {
        if (ch == '\n' or ch == '\r') {
            if (a.progress_line.items.len > 0) {
                handleProgressLine(a, a.progress_line.items);
                a.progress_line.clearRetainingCapacity();
            }
        } else if (a.progress_line.items.len < 2048) {
            a.progress_line.append(a.alloc, ch) catch {};
        }
    }
}

fn progressFlushLine(a: *App) void {
    if (a.progress_line.items.len == 0) return;
    handleProgressLine(a, a.progress_line.items);
    a.progress_line.clearRetainingCapacity();
}

fn installedSource(a: *App, name: []const u8) ?Source {
    return a.installed_map.get(name);
}

fn totalInstalled(a: *const App) usize {
    return a.installed_repo.items.len + a.installed_aur.items.len;
}

fn totalUpdates(a: *const App) usize {
    return a.updates_repo.items.len + a.updates_aur.items.len;
}

fn updateCounts(a: *App) void {
    const inst = totalInstalled(a);
    const repo_up = a.updates_repo.items.len;
    const aur_up = a.updates_aur.items.len;
    const up = repo_up + aur_up;
    var buf: [160]u8 = undefined;
    const counts = std.fmt.bufPrint(&buf, "Terpasang: {d}   ·   Update: {d}", .{ inst, up }) catch "";
    setLabelText(a.counts_label, counts);

    if (up > 0) {
        var lbuf: [64]u8 = undefined;
        const label = std.fmt.bufPrint(&lbuf, "Update Semua ({d})", .{up}) catch "Update Semua";
        setButtonLabel(a.update_all_btn, label);
        var tbuf: [100]u8 = undefined;
        const tip = std.fmt.bufPrint(&tbuf, "Update tersedia: {d} repo resmi, {d} AUR", .{ repo_up, aur_up }) catch "Update tersedia";
        c.gtk_widget_set_tooltip_text(a.update_all_btn, tip.ptr);
        c.gtk_widget_set_sensitive(a.update_all_btn, if (a.isLocked()) 0 else 1);
    } else {
        setButtonLabel(a.update_all_btn, "Update Semua");
        c.gtk_widget_set_tooltip_text(a.update_all_btn, "Tidak ada update tersedia");
        c.gtk_widget_set_sensitive(a.update_all_btn, 0);
    }
    c.gtk_widget_set_sensitive(a.refresh_btn, if (a.isRefreshing()) 0 else 1);
}

fn freeActionCtxs(a: *App) void {
    for (a.action_ctxs.items) |ctx| {
        a.alloc.free(ctx.name);
        a.alloc.destroy(ctx);
    }
    a.action_ctxs.clearRetainingCapacity();
}

fn rebuildInstalledMap(a: *App) void {
    a.installed_map.clearRetainingCapacity();
    for (a.installed_repo.items) |pkg| {
        a.installed_map.put(pkg.name, .repo) catch {};
    }
    for (a.installed_aur.items) |pkg| {
        a.installed_map.put(pkg.name, .aur) catch {};
    }
}

fn deinitPkgList(a: *App, list: *ArrayList(Pkg)) void {
    p.deinitPkgs(a.alloc, list);
}

fn deinitUpdateList(a: *App, list: *ArrayList(Update)) void {
    p.deinitUpdates(a.alloc, list);
}

fn freePendingOp(a: *App, op: PendingOp) void {
    switch (op) {
        .install, .remove, .update_one => |x| a.alloc.free(x.name),
        .update_all => {},
    }
}

fn freePendingAfterLock(a: *App) void {
    if (a.pending_after_lock) |op| {
        a.pending_after_lock = null;
        freePendingOp(a, op);
    }
}

fn checkPacmanLock() LockState {
    return switch (c.ryumart_pacman_lock_state()) {
        0 => .none,
        2 => .active,
        else => .stale,
    };
}

fn reportActiveLock(a: *App) void {
    const msg = "Pacman/paru sedang dipakai proses lain. Tunggu sampai selesai lalu coba lagi.";
    setNotice(a, msg);
    logAdd(a, "WARN", msg);
    updateCounts(a);
    render(a);
}

fn queueCleanLock(a: *App, op: PendingOp) void {
    a.busy = true;
    a.pending_after_lock = op;
    setNotice(a, "Lock pacman basi terdeteksi. Membersihkan lock lewat sudo...");
    setStatus(a, "Membersihkan lock pacman basi...");
    logAdd(a, "WARN", "Lock basi terdeteksi (/var/lib/pacman/db.lck). Membersihkan lewat sudo...");
    updateCounts(a);
    render(a);
    runTask(a, .clean_lock, &.{ "sudo", "-A", "-p", sudo_prompt, "rm", "-f", pacman_lock_path }, 60, null, .repo);
}

fn runTask(a: *App, kind: TaskKind, args: []const [*:0]const u8, timeout: c_int, name: ?[]const u8, source: Source) void {
    if (args.len > 40) return;
    const ctx = a.alloc.create(TaskCtx) catch return;
    ctx.* = .{
        .kind = kind,
        .seq = a.aur_seq,
        .name = if (name) |n| (a.alloc.dupe(u8, n) catch null) else null,
        .source = source,
    };
    var cargs: [42]?[*:0]const u8 = undefined;
    for (args, 0..) |arg, i| cargs[i] = arg;
    cargs[args.len] = null;
    c.ryumart_exec_async(@ptrCast(&cargs), timeout, onTaskDone, ctx);
}

fn runTaskStream(a: *App, kind: TaskKind, args: []const [*:0]const u8, timeout: c_int, name: ?[]const u8, source: Source) void {
    if (args.len > 40) return;
    const ctx = a.alloc.create(TaskCtx) catch return;
    ctx.* = .{
        .kind = kind,
        .seq = a.aur_seq,
        .name = if (name) |n| (a.alloc.dupe(u8, n) catch null) else null,
        .source = source,
    };
    var cargs: [42]?[*:0]const u8 = undefined;
    for (args, 0..) |arg, i| cargs[i] = arg;
    cargs[args.len] = null;
    c.ryumart_exec_async_stream(@ptrCast(&cargs), timeout, onTaskDone, onTaskChunk, ctx);
}

fn onTaskDone(exit_code: c_int, out_ptr: [*c]const u8, len: usize, userdata: ?*anyopaque) callconv(.c) void {
    const a = g_app orelse return;
    const ctx: *TaskCtx = @ptrCast(@alignCast(userdata orelse return));
    const out: []const u8 = if (out_ptr != null) out_ptr[0..len] else "";
    handleTask(a, ctx, exit_code, out);
    if (ctx.name) |n| a.alloc.free(n);
    a.alloc.destroy(ctx);
}

fn onTaskChunk(chunk_ptr: [*c]const u8, len: usize, userdata: ?*anyopaque) callconv(.c) void {
    const a = g_app orelse return;
    const ctx: *TaskCtx = @ptrCast(@alignCast(userdata orelse return));
    switch (ctx.kind) {
        .update_all_repo, .update_all_aur, .install, .remove, .update_one => {},
        else => return,
    }
    if (chunk_ptr == null or len == 0) return;
    progressFeed(a, chunk_ptr[0..len]);
}

fn outputTail(out: []const u8) []const u8 {
    var last: []const u8 = "";
    var best: []const u8 = "";
    var best_pri: u8 = 0;
    var it = std.mem.splitScalar(u8, out, '\n');
    while (it.next()) |raw| {
        const line = std.mem.trim(u8, raw, " \t\r");
        if (line.len == 0) continue;
        last = line;
        const noise = p.containsIgnoreCase(line, "bsdtar:") or
            p.containsIgnoreCase(line, "error exit delayed");
        var pri: u8 = 0;
        if (noise) {
            pri = 0;
        } else if (p.containsIgnoreCase(line, "==> error")) {
            pri = 3;
        } else if (p.containsIgnoreCase(line, "error:")) {
            pri = 2;
        } else if (p.containsIgnoreCase(line, "error") or p.containsIgnoreCase(line, "failed") or p.containsIgnoreCase(line, "failure") or p.containsIgnoreCase(line, "gagal")) {
            pri = 1;
        }
        if (pri >= best_pri and pri > 0) {
            best = line;
            best_pri = pri;
        }
    }
    var chosen = if (best.len > 0) best else last;
    if (chosen.len > 220) chosen = chosen[0..220];
    return chosen;
}

fn handleTask(a: *App, ctx: *TaskCtx, code: c_int, out: []const u8) void {
    switch (ctx.kind) {
        .refresh_catalog => {
            var parsed = p.parseSearch(a.alloc, out, .repo) catch {
                logAdd(a, "ERROR", "Gagal memproses daftar paket repo");
                refreshTaskDone(a);
                return;
            };
            var write: usize = 0;
            for (parsed.items) |pkg| {
                if (p.isOfficialRepo(pkg.repo)) {
                    parsed.items[write] = pkg;
                    write += 1;
                } else {
                    a.alloc.free(pkg.name);
                    a.alloc.free(pkg.version);
                    a.alloc.free(pkg.desc);
                    a.alloc.free(pkg.repo);
                }
            }
            parsed.items.len = write;
            deinitPkgList(a, &a.repo_pkgs);
            a.repo_pkgs = parsed;
            refreshTaskDone(a);
        },
        .refresh_installed_repo => {
            const parsed = p.parseInstalled(a.alloc, out, .repo) catch {
                refreshTaskDone(a);
                return;
            };
            a.installed_map.clearRetainingCapacity();
            deinitPkgList(a, &a.installed_repo);
            a.installed_repo = parsed;
            p.sortPkgs(&a.installed_repo);
            rebuildInstalledMap(a);
            refreshTaskDone(a);
        },
        .refresh_installed_aur => {
            const parsed = p.parseInstalled(a.alloc, out, .aur) catch {
                refreshTaskDone(a);
                return;
            };
            a.installed_map.clearRetainingCapacity();
            deinitPkgList(a, &a.installed_aur);
            a.installed_aur = parsed;
            p.sortPkgs(&a.installed_aur);
            rebuildInstalledMap(a);
            refreshTaskDone(a);
        },
        .refresh_updates_repo => {
            const parsed = p.parseUpdates(a.alloc, out, .repo) catch {
                refreshTaskDone(a);
                return;
            };
            deinitUpdateList(a, &a.updates_repo);
            a.updates_repo = parsed;
            p.sortUpdates(&a.updates_repo);
            if (code != 0 and code != 1 and code != 2) _ = parsed_empty_warn(a, out, code, "pacman -Qu");
            refreshTaskDone(a);
        },
        .refresh_updates_aur => {
            const parsed = p.parseUpdates(a.alloc, out, .aur) catch {
                refreshTaskDone(a);
                return;
            };
            deinitUpdateList(a, &a.updates_aur);
            a.updates_aur = parsed;
            p.sortUpdates(&a.updates_aur);
            refreshTaskDone(a);
        },
        .aur_search => {
            if (ctx.seq != a.aur_seq) return;
            a.aur_loading = false;
            if (a.aur_error) |e| a.alloc.free(e);
            a.aur_error = null;
            const parsed = p.parseSearch(a.alloc, out, .aur) catch {
                a.aur_error = a.alloc.dupe(u8, "Gagal memproses hasil AUR") catch null;
                render(a);
                return;
            };
            deinitPkgList(a, &a.aur_pkgs);
            a.aur_pkgs = parsed;
            if (code != 0 and a.aur_pkgs.items.len == 0) {
                const tail = outputTail(out);
                a.aur_error = std.fmt.allocPrint(a.alloc, "Pencarian AUR gagal (exit {d}){s}{s}", .{
                    code,
                    if (tail.len > 0) ": " else "",
                    tail,
                }) catch null;
            }
            render(a);
        },
        .clean_lock => {
            const op = a.pending_after_lock;
            a.pending_after_lock = null;
            if (code != 0) {
                if (op) |pend| freePendingOp(a, pend);
                a.busy = false;
                const tail = outputTail(out);
                const msg = if (tail.len > 0)
                    std.fmt.allocPrint(a.alloc, "Gagal membersihkan lock pacman basi: {s}", .{tail}) catch ""
                else
                    "Gagal membersihkan lock pacman basi. Cek halaman Aktivitas.";
                defer if (msg.len > 0) a.alloc.free(msg);
                setNotice(a, if (msg.len > 0) msg else "Gagal membersihkan lock pacman basi.");
                logAdd(a, "ERROR", if (msg.len > 0) msg else "Gagal membersihkan lock pacman basi.");
                updateCounts(a);
                render(a);
                return;
            }
            logAdd(a, "OK", "Lock pacman basi berhasil dibersihkan.");
            if (op) |pend| {
                switch (pend) {
                    .install => |x| {
                        startInstall(a, x.source, x.name);
                        a.alloc.free(x.name);
                    },
                    .remove => |x| {
                        startRemove(a, x.source, x.name);
                        a.alloc.free(x.name);
                    },
                    .update_one => |x| {
                        startUpdateOne(a, x.source, x.name);
                        a.alloc.free(x.name);
                    },
                    .update_all => startUpdateAllNow(a),
                }
            } else {
                a.busy = false;
                updateCounts(a);
                render(a);
            }
        },
        .install, .remove, .update_one => {
            a.busy = false;
            const name = ctx.name orelse "paket";
            const ok = code == 0;
            progressFinish(a, ok);
            if (ok) {
                const msg = switch (ctx.kind) {
                    .install => std.fmt.allocPrint(a.alloc, "Berhasil memasang {s}.", .{name}) catch "",
                    .remove => std.fmt.allocPrint(a.alloc, "Berhasil menghapus {s}.", .{name}) catch "",
                    else => std.fmt.allocPrint(a.alloc, "Berhasil memperbarui {s}.", .{name}) catch "",
                };
                defer if (msg.len > 0) a.alloc.free(@constCast(msg));
                txnFinish(a, .done, "");
                setNotice(a, msg);
                logAdd(a, "OK", msg);
            } else {
                const tail = outputTail(out);
                const msg = std.fmt.allocPrint(a.alloc, "Gagal {s} {s} (exit {d}).", .{
                    switch (ctx.kind) {
                        .install => "memasang",
                        .remove => "menghapus",
                        else => "memperbarui",
                    },
                    name,
                    code,
                }) catch "";
                defer if (msg.len > 0) a.alloc.free(@constCast(msg));
                const locked = std.mem.indexOf(u8, out, "unable to lock database") != null;
                const lock_note = "Database pacman terkunci (db.lck). Tutup proses pacman/paru lain lalu coba lagi.";
                const notice_msg = if (locked)
                    lock_note
                else if (tail.len > 0)
                    std.fmt.allocPrint(a.alloc, "{s} {s}", .{ msg, tail }) catch ""
                else
                    "";
                defer if (notice_msg.len > 0 and notice_msg.ptr != lock_note.ptr) a.alloc.free(@constCast(notice_msg));
                setNotice(a, if (notice_msg.len > 0) notice_msg else msg);
                if (notice_msg.len > 0 and notice_msg.ptr != lock_note.ptr) {
                    logAdd(a, "ERROR", notice_msg);
                } else if (tail.len > 0) {
                    const logmsg = std.fmt.allocPrint(a.alloc, "{s} Detail: {s}", .{ if (locked) lock_note else msg, tail }) catch "";
                    defer if (logmsg.len > 0) a.alloc.free(logmsg);
                    logAdd(a, "ERROR", logmsg);
                } else logAdd(a, "ERROR", if (locked) lock_note else msg);
                txnFinish(a, .failed, if (tail.len > 0) tail else msg);
            }
            startRefresh(a);
        },
        .update_all_repo => {
            const ok = code == 0;
            progressFinish(a, ok);
            if (ok) {
                logAdd(a, "OK", "Update repo resmi selesai.");
            } else {
                const tail = outputTail(out);
                const locked = std.mem.indexOf(u8, out, "unable to lock database") != null;
                const lock_note = "Database pacman terkunci (db.lck). Tutup proses pacman/paru lain lalu coba lagi.";
                const base_msg = if (locked) lock_note else "Update repo resmi gagal. Cek halaman Aktivitas.";
                const notice_msg = if (!locked and tail.len > 0)
                    std.fmt.allocPrint(a.alloc, "Update repo resmi gagal: {s}", .{tail}) catch ""
                else
                    "";
                logAdd(a, "ERROR", if (tail.len > 0) tail else base_msg);
                txnFinish(a, .failed, if (tail.len > 0) tail else base_msg);
                a.busy = false;
                a.pending_update_aur = false;
                if (notice_msg.len > 0) {
                    setNotice(a, notice_msg);
                    a.alloc.free(notice_msg);
                } else setNotice(a, base_msg);
                startRefresh(a);
                return;
            }
            if (a.pending_update_aur and a.updates_aur.items.len > 0) {
                startUpdateAllAur(a);
                return;
            }
            a.busy = false;
            a.pending_update_aur = false;
            finishUpdateSuccess(a);
        },
        .update_all_aur => {
            a.busy = false;
            a.pending_update_aur = false;
            const ok = code == 0;
            progressFinish(a, ok);
            if (ok) {
                logAdd(a, "OK", "Update AUR selesai.");
                finishUpdateSuccess(a);
            } else {
                const tail = outputTail(out);
                const base_msg = "Update AUR gagal. Cek halaman Aktivitas.";
                const notice_msg = if (tail.len > 0)
                    std.fmt.allocPrint(a.alloc, "Update AUR gagal: {s}", .{tail}) catch ""
                else
                    "";
                logAdd(a, "ERROR", if (tail.len > 0) tail else base_msg);
                txnFinish(a, .failed, if (tail.len > 0) tail else base_msg);
                if (notice_msg.len > 0) {
                    setNotice(a, notice_msg);
                    a.alloc.free(notice_msg);
                } else setNotice(a, base_msg);
            }
            startRefresh(a);
        },
    }
}

fn notifyRestartRequired(message: []const u8) void {
    const zbody = cstr(message);
    defer std.heap.c_allocator.free(zbody);
    var argv = [_:null]?[*:0]const u8{
        "notify-send", "-a", "RyuMart", "-i", "ryumart", "-u", "critical", "Restart disarankan", zbody.ptr,
    };
    c.ryumart_spawn_detached(@ptrCast(&argv));
}

fn finishUpdateSuccess(a: *App) void {
    txnFinish(a, .done, "");
    logAdd(a, "OK", "Semua update selesai dipasang.");
    if (restartWarningMessage(a)) |warn| {
        defer a.alloc.free(warn);
        setNotice(a, warn);
        logAdd(a, "WARN", warn);
        notifyRestartRequired(warn);
    } else {
        setNotice(a, "Semua update selesai dipasang.");
        logAdd(a, "OK", "Semua update selesai.");
    }
    startRefresh(a);
}

fn parsed_empty_warn(a: *App, out: []const u8, code: c_int, tool: []const u8) bool {
    const tail = outputTail(out);
    if (tail.len > 0) {
        const msg = std.fmt.allocPrint(a.alloc, "{s} keluar dengan kode {d}: {s}", .{ tool, code, tail }) catch return false;
        defer a.alloc.free(msg);
        logAdd(a, "WARN", msg);
    }
    return true;
}

fn refreshTaskDone(a: *App) void {
    if (a.pending_refresh > 0) a.pending_refresh -= 1;
    if (a.pending_refresh == 0) {
        finishRefresh(a);
    } else {
        updateCounts(a);
        render(a);
    }
}

fn updateSummary(a: *App) []u8 {
    return p.formatUpdateSummary(a.alloc, a.updates_repo.items.len, a.updates_aur.items.len) catch a.alloc.dupe(u8, "") catch unreachable;
}

fn notifyUpdateAvailable(a: *App, total: usize, summary: []const u8) void {
    const body = std.fmt.allocPrint(a.alloc, "{d} update siap dipasang ({s}). Buka RyuMart untuk memperbarui.", .{ total, summary }) catch return;
    defer a.alloc.free(body);
    const zbody = cstr(body);
    defer std.heap.c_allocator.free(zbody);
    var argv = [_:null]?[*:0]const u8{
        "notify-send", "-a", "RyuMart", "-i", "ryumart", "-u", "normal", "Update tersedia", zbody.ptr,
    };
    c.ryumart_spawn_detached(@ptrCast(&argv));
}

fn finishRefresh(a: *App) void {
    updateCounts(a);
    const repo_up = a.updates_repo.items.len;
    const aur_up = a.updates_aur.items.len;
    const up = repo_up + aur_up;
    if (up > 0) {
        const summary = updateSummary(a);
        defer a.alloc.free(summary);
        const imp_list = collectImportantUpdates(a);
        defer if (imp_list) |x| a.alloc.free(x);
        const notice = if (imp_list) |imp|
            std.fmt.allocPrint(a.alloc, "Ada {d} update tersedia ({s}). Perhatian: paket penting ({s}) ikut diperbarui — restart disarankan setelah update.", .{ up, summary, imp }) catch ""
        else
            std.fmt.allocPrint(a.alloc, "Ada {d} update tersedia ({s}).", .{ up, summary }) catch "";
        defer if (notice.len > 0) a.alloc.free(@constCast(notice));
        const current = c.gtk_label_get_text(@ptrCast(a.notice_label));
        const current_slice: []const u8 = if (current != null) std.mem.span(current) else "";
        if (!std.mem.startsWith(u8, current_slice, "Berhasil") and !std.mem.startsWith(u8, current_slice, "Semua update") and !std.mem.startsWith(u8, current_slice, "Gagal") and !std.mem.startsWith(u8, current_slice, "Restart") and !std.mem.startsWith(u8, current_slice, "Perhatian")) {
            setNotice(a, notice);
        }
        notifyUpdateAvailable(a, up, summary);
        if (imp_list != null) logAdd(a, "WARN", notice) else logAdd(a, "INFO", notice);
    }
    var buf: [256]u8 = undefined;
    const status = std.fmt.bufPrint(&buf, "Siap · {d} paket repo · {d} terpasang · {d} update", .{
        a.repo_pkgs.items.len, totalInstalled(a), up,
    }) catch "Siap";
    setStatus(a, status);
    const logmsg = std.fmt.allocPrint(a.alloc, "Refresh selesai: repo={d}, terpasang={d}, update={d} ({d} repo, {d} AUR)", .{
        a.repo_pkgs.items.len, totalInstalled(a), up, repo_up, aur_up,
    }) catch "";
    defer if (logmsg.len > 0) a.alloc.free(logmsg);
    logAdd(a, "OK", logmsg);
    render(a);
}

fn startRefresh(a: *App) void {
    if (a.isRefreshing()) return;
    a.pending_refresh = 5;
    setStatus(a, "Memuat paket repo, terpasang, dan update...");
    updateCounts(a);
    render(a);
    runTask(a, .refresh_catalog, &.{ "pacman", "-Ss" }, 90, null, .repo);
    runTask(a, .refresh_installed_repo, &.{ "pacman", "-Qn" }, 30, null, .repo);
    runTask(a, .refresh_installed_aur, &.{ "paru", "-Qm" }, 30, null, .aur);
    runTask(a, .refresh_updates_repo, &.{ "pacman", "-Qu" }, 30, null, .repo);
    runTask(a, .refresh_updates_aur, &.{ "paru", "-Qua" }, 45, null, .aur);
}

fn startAurSearch(a: *App) void {
    const q = a.query();
    if (q.len == 0) {
        a.aur_seq +%= 1;
        a.aur_loading = false;
        if (a.aur_error) |e| a.alloc.free(e);
        a.aur_error = null;
        deinitPkgList(a, &a.aur_pkgs);
        a.aur_pkgs = .empty;
        render(a);
        return;
    }
    if (a.aur_timer_id != 0) {
        _ = c.g_source_remove(a.aur_timer_id);
        a.aur_timer_id = 0;
    }
    a.aur_seq +%= 1;
    a.aur_loading = true;
    if (a.aur_error) |e| a.alloc.free(e);
    a.aur_error = null;
    deinitPkgList(a, &a.aur_pkgs);
    a.aur_pkgs = .empty;
    render(a);
    const zq = cstr(q);
    defer std.heap.c_allocator.free(zq);
    runTask(a, .aur_search, &.{ "paru", "-Ss", "--aur", "--limit", "120", zq.ptr }, 60, null, .aur);
}

fn startInstall(a: *App, source: Source, name: []const u8) void {
    const pkg = a.alloc.dupe(u8, name) catch return;
    defer a.alloc.free(pkg);
    const z = cstr(pkg);
    defer std.heap.c_allocator.free(z);
    a.busy = true;
    clearRestartState(a);
    progressBeginSingle(a, .install, pkg);
    txnStart(a, .install, pkg);
    setNotice(a, "");
    setStatus(a, if (source == .aur) "Memasang dari AUR..." else "Memasang dari repo resmi...");
    const start_msg = std.fmt.allocPrint(a.alloc, "Mulai pasang {s} ({s})", .{ pkg, if (source == .aur) "AUR" else "repo" }) catch "";
    defer if (start_msg.len > 0) a.alloc.free(start_msg);
    logAdd(a, "INFO", start_msg);
    updateCounts(a);
    switchPage(a, .instalasi);
    if (source == .aur) {
        runTaskStream(a, .install, &.{ "paru", "--sudoflags=-A", "--skipreview", "-S", "--aur", "--noconfirm", z.ptr }, 0, pkg, source);
    } else {
        runTaskStream(a, .install, &.{ "sudo", "-A", "-p", sudo_prompt, "pacman", "-S", "--noconfirm", z.ptr }, 0, pkg, source);
    }
}

fn runInstall(a: *App, source: Source, name: []const u8) void {
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    switch (checkPacmanLock()) {
        .none => startInstall(a, source, name),
        .active => reportActiveLock(a),
        .stale => {
            const n = a.alloc.dupe(u8, name) catch return;
            queueCleanLock(a, .{ .install = .{ .source = source, .name = n } });
        },
    }
}

fn startRemove(a: *App, source: Source, name: []const u8) void {
    const pkg = a.alloc.dupe(u8, name) catch return;
    defer a.alloc.free(pkg);
    const z = cstr(pkg);
    defer std.heap.c_allocator.free(z);
    a.busy = true;
    clearRestartState(a);
    progressBeginSingle(a, .remove, pkg);
    txnStart(a, .remove, pkg);
    setNotice(a, "");
    setStatus(a, "Menghapus paket...");
    const msg = std.fmt.allocPrint(a.alloc, "Mulai hapus {s}", .{pkg}) catch "";
    defer if (msg.len > 0) a.alloc.free(msg);
    logAdd(a, "INFO", msg);
    updateCounts(a);
    switchPage(a, .instalasi);
    runTaskStream(a, .remove, &.{ "sudo", "-A", "-p", sudo_prompt, "pacman", "-Rns", "--noconfirm", z.ptr }, 0, pkg, source);
}

fn runRemove(a: *App, source: Source, name: []const u8) void {
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    switch (checkPacmanLock()) {
        .none => startRemove(a, source, name),
        .active => reportActiveLock(a),
        .stale => {
            const n = a.alloc.dupe(u8, name) catch return;
            queueCleanLock(a, .{ .remove = .{ .source = source, .name = n } });
        },
    }
}

fn startUpdateOne(a: *App, source: Source, name: []const u8) void {
    const pkg = a.alloc.dupe(u8, name) catch return;
    defer a.alloc.free(pkg);
    const z = cstr(pkg);
    defer std.heap.c_allocator.free(z);
    a.busy = true;
    clearRestartState(a);
    progressBeginSingle(a, .update, pkg);
    txnStart(a, .update_one, pkg);
    setNotice(a, "");
    setStatus(a, "Memperbarui paket...");
    const msg = std.fmt.allocPrint(a.alloc, "Mulai update {s}", .{pkg}) catch "";
    defer if (msg.len > 0) a.alloc.free(msg);
    logAdd(a, "INFO", msg);
    updateCounts(a);
    switchPage(a, .instalasi);
    if (source == .aur) {
        runTaskStream(a, .update_one, &.{ "paru", "--sudoflags=-A", "--skipreview", "-S", "--aur", "--noconfirm", z.ptr }, 0, pkg, source);
    } else {
        runTaskStream(a, .update_one, &.{ "sudo", "-A", "-p", sudo_prompt, "pacman", "-S", "--noconfirm", z.ptr }, 0, pkg, source);
    }
}

fn runUpdateOne(a: *App, source: Source, name: []const u8) void {
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    switch (checkPacmanLock()) {
        .none => startUpdateOne(a, source, name),
        .active => reportActiveLock(a),
        .stale => {
            const n = a.alloc.dupe(u8, name) catch return;
            queueCleanLock(a, .{ .update_one = .{ .source = source, .name = n } });
        },
    }
}

fn startUpdateAllAur(a: *App) void {
    a.busy = true;
    if (a.active_txn == null) txnStart(a, .update_all, "Update Semua");
    progressBegin(a, true);
    setStatus(a, "Memperbarui paket AUR...");
    updateCounts(a);
    switchPage(a, .instalasi);
    runTaskStream(a, .update_all_aur, &.{ "paru", "--sudoflags=-A", "--skipreview", "-Sua", "--noconfirm" }, 0, null, .aur);
}

fn startUpdateAllNow(a: *App) void {
    const repo_up = a.updates_repo.items.len;
    const aur_up = a.updates_aur.items.len;
    if (repo_up + aur_up == 0) {
        a.busy = false;
        setNotice(a, "Tidak ada update tersedia.");
        updateCounts(a);
        render(a);
        return;
    }
    clearRestartState(a);
    a.busy = true;
    a.pending_update_aur = aur_up > 0;
    setNotice(a, "");
    updateCounts(a);
    if (repo_up > 0) {
        txnStart(a, .update_all, "Update Semua");
        progressBegin(a, false);
        setStatus(a, "Memperbarui repo resmi (pacman -Syu)...");
        logAdd(a, "INFO", "Mulai update repo resmi (pacman -Syu)");
        switchPage(a, .instalasi);
        runTaskStream(a, .update_all_repo, &.{ "sudo", "-A", "-p", sudo_prompt, "pacman", "-Syu", "--noconfirm" }, 0, null, .repo);
    } else {
        setStatus(a, "Memperbarui paket AUR...");
        logAdd(a, "INFO", "Mulai update AUR (paru -Sua)");
        startUpdateAllAur(a);
    }
}

fn executeUpdateAll(a: *App) void {
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    const repo_up = a.updates_repo.items.len;
    const aur_up = a.updates_aur.items.len;
    if (repo_up + aur_up == 0) {
        setNotice(a, "Tidak ada update tersedia.");
        return;
    }
    switch (checkPacmanLock()) {
        .none => startUpdateAllNow(a),
        .active => reportActiveLock(a),
        .stale => queueCleanLock(a, .update_all),
    }
}

fn onActionClicked(_: ?*c.GtkButton, data: ?*anyopaque) callconv(.c) void {
    const a = app();
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    const ctx: *ActionCtx = @ptrCast(@alignCast(data orelse return));
    switch (ctx.kind) {
        .install => runInstall(a, ctx.source, ctx.name),
        .remove => showConfirmRemove(a, ctx.source, ctx.name),
        .update_one => runUpdateOne(a, ctx.source, ctx.name),
    }
}

fn onNavClicked(_: ?*c.GtkButton, data: ?*anyopaque) callconv(.c) void {
    const a = app();
    const raw = @intFromPtr(data orelse return);
    if (raw == 0 or raw > page_count) return;
    switchPage(a, @fromBackingInt(@intCast(raw - 1)));
}

fn onChipClicked(_: ?*c.GtkButton, data: ?*anyopaque) callconv(.c) void {
    const a = app();
    const raw = @intFromPtr(data orelse return);
    if (raw == 0 or raw > p.categories.len) return;
    a.category = @fromBackingInt(@intCast(raw - 1));
    updateChipStyles(a);
    render(a);
}

fn onMainClose(_: ?*c.GtkWindow, _: ?*anyopaque) callconv(.c) c.gboolean {
    const a = app();
    if (a.busy) {
        setNotice(a, "Proses instalasi/update masih berjalan. Tunggu sampai selesai sebelum menutup RyuMart.");
        return 1;
    }
    return 0;
}

fn onRefreshClicked(_: ?*c.GtkButton, _: ?*anyopaque) callconv(.c) void {
    const a = app();
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    logAdd(a, "INFO", "Refresh manual dimulai");
    startRefresh(a);
}

fn onUpdateAllClicked(_: ?*c.GtkButton, _: ?*anyopaque) callconv(.c) void {
    const a = app();
    if (a.isLocked()) {
        setNotice(a, "Masih ada proses yang berjalan. Tunggu sampai selesai.");
        return;
    }
    const repo_up = a.updates_repo.items.len;
    const aur_up = a.updates_aur.items.len;
    const up = repo_up + aur_up;
    if (up == 0) {
        setNotice(a, "Tidak ada update tersedia.");
        return;
    }
    const summary = updateSummary(a);
    defer a.alloc.free(summary);
    const ways = if (repo_up > 0 and aur_up > 0)
        "repo resmi (pacman -Syu) lalu AUR (paru -Sua)"
    else if (repo_up > 0)
        "repo resmi (pacman -Syu)"
    else
        "AUR (paru -Sua)";
    const base_msg = std.fmt.allocPrint(a.alloc, "Perbarui {d} update ({s}) lewat {s}? Proses bisa memakan waktu dan mungkin meminta kata sandi sudo.", .{ up, summary, ways }) catch return;
    defer a.alloc.free(base_msg);
    const imp_list = collectImportantUpdates(a);
    defer if (imp_list) |x| a.alloc.free(x);
    const msg = if (imp_list) |imp|
        std.fmt.allocPrint(a.alloc, "{s}\n\nPerhatian: paket penting ({s}) ikut diperbarui; restart disarankan setelah selesai.", .{ base_msg, imp }) catch return
    else
        base_msg;
    defer if (msg.ptr != base_msg.ptr) a.alloc.free(msg);
    showConfirm(a, "Konfirmasi Update Semua", msg, .update_all);
}

fn onSearchChanged(_: ?*c.GtkSearchEntry, _: ?*anyopaque) callconv(.c) void {
    const a = app();
    const text = c.gtk_editable_get_text(@ptrCast(a.search_entry));
    const slice: []const u8 = if (text != null) std.mem.span(text) else "";
    const n = @min(slice.len, a.query_buf.len);
    @memcpy(a.query_buf[0..n], slice[0..n]);
    a.query_len = n;
    if (a.page == .aur) {
        a.aur_seq +%= 1;
        if (a.aur_timer_id != 0) {
            _ = c.g_source_remove(a.aur_timer_id);
            a.aur_timer_id = 0;
        }
        if (a.query().len == 0) {
            startAurSearch(a);
        } else {
            a.aur_timer_id = c.g_timeout_add(350, onAurTimeout, null);
            a.aur_loading = true;
            render(a);
        }
    } else {
        render(a);
    }
}

fn onAurTimeout(_: ?*anyopaque) callconv(.c) c.gboolean {
    const a = app();
    a.aur_timer_id = 0;
    if (a.page == .aur and a.query().len > 0) startAurSearch(a);
    return 0;
}

fn switchPage(a: *App, page: Page) void {
    a.page = page;
    for (0..page_count) |i| {
        const btn = a.nav_buttons[i];
        if (i == @backingInt(page)) addClass(btn, "active") else removeClass(btn, "active");
    }
    c.gtk_widget_set_visible(a.chips_flow, if (page == .catalog or page == .aur) 1 else 0);
    if (page == .aur) {
        if (a.query().len > 0) {
            startAurSearch(a);
            return;
        }
        readyAurEmpty(a);
    }
    render(a);
}

fn readyAurEmpty(a: *App) void {
    if (a.aur_error) |e| a.alloc.free(e);
    a.aur_error = null;
    a.aur_loading = false;
    deinitPkgList(a, &a.aur_pkgs);
    a.aur_pkgs = .empty;
    render(a);
}

fn updateChipStyles(a: *App) void {
    for (p.categories, 0..) |cat, i| {
        if (cat == a.category) addClass(a.chip_buttons[i], "active") else removeClass(a.chip_buttons[i], "active");
    }
}

fn showConfirmRemove(a: *App, source: Source, name: []const u8) void {
    const msg = std.fmt.allocPrint(a.alloc, "Hapus paket {s} beserta dependensi yang tidak lagi dibutuhkan? Tindakan ini mungkin meminta kata sandi sudo.", .{name}) catch return;
    defer a.alloc.free(msg);
    showConfirm(a, "Konfirmasi Hapus Paket", msg, .{ .remove = .{ .source = source, .name = a.alloc.dupe(u8, name) catch return } });
}

fn clearConfirm(a: *App) void {
    if (a.pending_confirm) |act| {
        switch (act) {
            .remove => |r| a.alloc.free(r.name),
            else => {},
        }
        a.pending_confirm = null;
    }
}

fn showConfirm(a: *App, title: []const u8, message: []const u8, action: ConfirmAction) void {
    if (a.confirm_win) |old| {
        c.gtk_window_destroy(@ptrCast(old));
        a.confirm_win = null;
        clearConfirm(a);
    }
    a.pending_confirm = action;
    const win = c.gtk_window_new();
    a.confirm_win = win;
    addClass(win, "dialog-win");
    const ztitle = cstr(title);
    defer std.heap.c_allocator.free(ztitle);
    c.gtk_window_set_title(@ptrCast(win), ztitle.ptr);
    c.gtk_window_set_transient_for(@ptrCast(win), @ptrCast(a.window));
    c.gtk_window_set_modal(@ptrCast(win), 1);
    c.gtk_window_set_default_size(@ptrCast(win), 470, 190);
    c.gtk_window_set_resizable(@ptrCast(win), 0);
    _ = c.g_signal_connect_data(@ptrCast(win), "close-request", @ptrCast(&onConfirmClosed), null, null, 0);

    const box = makeBox(c.GTK_ORIENTATION_VERTICAL, 12, "dialog-box");
    setMargins(box, 18, 16, 18, 18);
    const tl = makeLabel(title, "dialog-title");
    c.gtk_label_set_xalign(@ptrCast(tl), 0.0);
    const ml = makeLabel(message, "dialog-msg");
    c.gtk_label_set_xalign(@ptrCast(ml), 0.0);
    c.gtk_label_set_wrap(@ptrCast(ml), 1);
    c.gtk_label_set_max_width_chars(@ptrCast(ml), 48);
    c.gtk_widget_set_vexpand(ml, 1);
    boxAppend(box, tl);
    boxAppend(box, ml);

    const btns = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 8, null);
    c.gtk_widget_set_halign(btns, c.GTK_ALIGN_END);
    const cancel = makeButton("Batal", null);
    connectClicked(cancel, onConfirmCancel, null);
    const ok = makeButton(if (action == .update_all) "Update Semua" else "Hapus", "danger");
    if (action == .update_all) {
        removeClass(ok, "danger");
        addClass(ok, "suggested");
    }
    connectClicked(ok, onConfirmOk, null);
    boxAppend(btns, cancel);
    boxAppend(btns, ok);
    boxAppend(box, btns);
    c.gtk_window_set_child(@ptrCast(win), box);
    c.gtk_window_present(@ptrCast(win));
}

fn onConfirmClosed(_: ?*c.GtkWindow, _: ?*anyopaque) callconv(.c) c.gboolean {
    const a = app();
    a.confirm_win = null;
    clearConfirm(a);
    return 0;
}

fn onConfirmCancel(_: ?*c.GtkButton, _: ?*anyopaque) callconv(.c) void {
    const a = app();
    if (a.confirm_win) |w| {
        c.gtk_window_destroy(@ptrCast(w));
        a.confirm_win = null;
    }
    clearConfirm(a);
}

fn onConfirmOk(_: ?*c.GtkButton, _: ?*anyopaque) callconv(.c) void {
    const a = app();
    const act = a.pending_confirm orelse return;
    a.pending_confirm = null;
    if (a.confirm_win) |w| {
        a.confirm_win = null;
        c.gtk_window_destroy(@ptrCast(w));
    }
    switch (act) {
        .update_all => executeUpdateAll(a),
        .remove => |r| {
            const name_copy = a.alloc.dupe(u8, r.name) catch {
                a.alloc.free(r.name);
                return;
            };
            a.alloc.free(r.name);
            defer a.alloc.free(name_copy);
            runRemove(a, r.source, name_copy);
        },
    }
}

fn boxAppend(box: *c.GtkWidget, child: *c.GtkWidget) void {
    c.gtk_box_append(@ptrCast(box), child);
}

fn makeBadge(text: []const u8, class_name: ?[]const u8) *c.GtkWidget {
    const w = makeLabel(text, "badge");
    if (class_name) |cl| addClass(w, cl);
    c.gtk_widget_set_valign(w, c.GTK_ALIGN_CENTER);
    return w;
}

fn makeEmpty(box: *c.GtkWidget, title_text: []const u8, subtitle: []const u8) void {
    const wrap = makeBox(c.GTK_ORIENTATION_VERTICAL, 6, "empty-box");
    c.gtk_widget_set_halign(wrap, c.GTK_ALIGN_CENTER);
    c.gtk_widget_set_valign(wrap, c.GTK_ALIGN_CENTER);
    c.gtk_widget_set_vexpand(wrap, 1);
    const tl = makeLabel(title_text, "empty-title");
    const sl = makeLabel(subtitle, "pkg-desc");
    c.gtk_label_set_wrap(@ptrCast(sl), 1);
    c.gtk_label_set_justify(@ptrCast(sl), c.GTK_JUSTIFY_CENTER);
    boxAppend(wrap, tl);
    boxAppend(wrap, sl);
    boxAppend(box, wrap);
}

fn addPkgRow(
    a: *App,
    box: *c.GtkWidget,
    name: []const u8,
    source: Source,
    badge_text: []const u8,
    badge_class: ?[]const u8,
    version: []const u8,
    desc: []const u8,
    installed: bool,
    action: ?ActionKind,
    important: bool,
) void {
    const row = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 10, "pkg-row");
    rowAppend(row, makeBadge(badge_text, badge_class));

    const col = makeBox(c.GTK_ORIENTATION_VERTICAL, 2, null);
    c.gtk_widget_set_hexpand(col, 1);
    const top = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 8, null);
    boxAppend(top, makeLabel(name, "pkg-name"));
    boxAppend(top, makeLabel(version, "pkg-ver"));
    if (installed and action == .install) boxAppend(top, makeBadge("TERPASANG", "installed"));
    if (important) boxAppend(top, makeBadge("PENTING", "important"));
    boxAppend(col, top);
    const dl = makeLabel(desc, "pkg-desc");
    c.gtk_label_set_xalign(@ptrCast(dl), 0.0);
    c.gtk_label_set_ellipsize(@ptrCast(dl), c.PANGO_ELLIPSIZE_END);
    c.gtk_label_set_max_width_chars(@ptrCast(dl), 70);
    c.gtk_widget_set_hexpand(dl, 1);
    boxAppend(col, dl);
    rowAppend(row, col);

    if (action) |act| {
        const label = switch (act) {
            .install => "Install",
            .remove => "Hapus",
            .update_one => "Update",
        };
        const cls: ?[]const u8 = switch (act) {
            .install => "suggested",
            .remove => "danger",
            .update_one => "suggested",
        };
        const btn = makeButton(label, cls);
        c.gtk_widget_set_valign(btn, c.GTK_ALIGN_CENTER);
        c.gtk_widget_set_sensitive(btn, if (a.isLocked()) 0 else 1);
        const ctx = a.alloc.create(ActionCtx) catch {
            boxAppend(box, row);
            return;
        };
        ctx.* = .{
            .kind = act,
            .source = source,
            .name = a.alloc.dupe(u8, name) catch {
                a.alloc.destroy(ctx);
                boxAppend(box, row);
                return;
            },
        };
        a.action_ctxs.append(a.alloc, ctx) catch {
            a.alloc.free(ctx.name);
            a.alloc.destroy(ctx);
            boxAppend(box, row);
            return;
        };
        connectClicked(btn, onActionClicked, ctx);
        rowAppend(row, btn);
    }
    boxAppend(box, row);
}

fn rowAppend(row: *c.GtkWidget, child: *c.GtkWidget) void {
    c.gtk_box_append(@ptrCast(row), child);
}

fn beginRows(a: *App) *c.GtkWidget {
    freeActionCtxs(a);
    const box = makeBox(c.GTK_ORIENTATION_VERTICAL, 6, "rows-box");
    c.gtk_scrolled_window_set_child(@ptrCast(a.list_scroll), box);
    return box;
}

fn setPageHead(a: *App, title_text: []const u8, sub_text: []const u8) void {
    setLabelText(a.page_title, title_text);
    setLabelText(a.page_subtitle, sub_text);
}

fn filteredCount(a: *App, list: *const ArrayList(Pkg), use_category: bool) usize {
    var count: usize = 0;
    for (list.items) |*pkg| {
        if (use_category and !p.categoryMatches(a.category, pkg)) continue;
        if (!p.matchesQuery(pkg, a.query())) continue;
        count += 1;
    }
    return count;
}

fn renderCatalog(a: *App) void {
    const q = a.query();
    const total = filteredCount(a, &a.repo_pkgs, true);
    const limit: usize = 300;
    const shown = @min(total, limit);
    var sub_buf: [256]u8 = undefined;
    const loading_empty = a.isRefreshing() and a.repo_pkgs.items.len == 0;
    const base_sub = if (loading_empty)
        "Memuat daftar paket repo resmi..."
    else if (total > 0)
        std.fmt.bufPrint(&sub_buf, "{d} paket cocok · menampilkan {d} teratas · {d} total paket repo{s}", .{
            total, shown, a.repo_pkgs.items.len,
            if (a.isRefreshing()) " · memeriksa update..." else "",
        }) catch ""
    else
        "Tidak ada paket yang cocok.";
    setPageHead(a, "Katalog Repo Resmi", base_sub);
    const box = beginRows(a);
    if (loading_empty) {
        makeEmpty(box, "Memuat katalog...", "Mengambil daftar paket dari repo resmi Arch Linux.");
        return;
    }
    if (total == 0) {
        makeEmpty(box, "Paket tidak ditemukan", "Coba kata kunci lain atau ganti filter kategori.");
        return;
    }
    var placed: usize = 0;
    for (a.repo_pkgs.items) |*pkg| {
        if (placed >= limit) break;
        if (!p.categoryMatches(a.category, pkg)) continue;
        if (!p.matchesQuery(pkg, q)) continue;
        const inst = installedSource(a, pkg.name) != null;
        addPkgRow(a, box, pkg.name, .repo, pkg.repo, "repo", pkg.version, pkg.desc, inst, if (inst) .remove else .install, false);
        placed += 1;
    }
}

fn renderAur(a: *App) void {
    const q = a.query();
    if (q.len == 0) {
        setPageHead(a, "AUR", "Cari paket AUR dari kolom pencarian di atas. Hasil bisa difilter per kategori.");
        const box = beginRows(a);
        makeEmpty(box, "Cari di AUR", "Ketik nama paket atau kata kunci, lalu tekan Enter atau tunggu sebentar.");
        return;
    }
    if (a.aur_loading) {
        const sub = std.fmt.allocPrint(a.alloc, "Mencari \"{s}\" di AUR...", .{q}) catch "";
        defer if (sub.len > 0) a.alloc.free(sub);
        setPageHead(a, "AUR", sub);
        const box = beginRows(a);
        makeEmpty(box, "Mencari paket AUR...", "Mengambil hasil dari paru.");
        return;
    }
    if (a.aur_error) |err| {
        setPageHead(a, "AUR", "Pencarian AUR gagal.");
        const box = beginRows(a);
        makeEmpty(box, "Gagal mencari di AUR", err);
        return;
    }
    const total = filteredCount(a, &a.aur_pkgs, true);
    const limit: usize = 200;
    const shown = @min(total, limit);
    var sub_buf: [256]u8 = undefined;
    const sub = std.fmt.bufPrint(&sub_buf, "{d} paket AUR cocok untuk \"{s}\" · menampilkan {d}", .{ total, q, shown }) catch "";
    setPageHead(a, "AUR", sub);
    const box = beginRows(a);
    if (total == 0) {
        makeEmpty(box, "Tidak ada paket AUR yang cocok", "Coba kata kunci lain atau reset filter kategori ke Semua.");
        return;
    }
    var placed: usize = 0;
    for (a.aur_pkgs.items) |*pkg| {
        if (placed >= limit) break;
        if (!p.categoryMatches(a.category, pkg)) continue;
        if (!p.matchesQuery(pkg, q)) continue;
        const inst = installedSource(a, pkg.name) != null;
        addPkgRow(a, box, pkg.name, .aur, "AUR", "aur", pkg.version, pkg.desc, inst, if (inst) .remove else .install, false);
        placed += 1;
    }
}

fn installedMatches(a: *App, pkg: *const Pkg) bool {
    return p.matchesQuery(pkg, a.query());
}

fn renderInstalled(a: *App) void {
    const repo = &a.installed_repo;
    const aur = &a.installed_aur;
    var total: usize = 0;
    for (repo.items) |*pkg| {
        if (installedMatches(a, pkg)) total += 1;
    }
    for (aur.items) |*pkg| {
        if (installedMatches(a, pkg)) total += 1;
    }
    var sub_buf: [200]u8 = undefined;
    const sub = if (a.isRefreshing() and total == 0)
        "Memuat daftar paket terpasang..."
    else
        std.fmt.bufPrint(&sub_buf, "{d} paket terpasang ({d} repo resmi, {d} AUR)", .{ total, repo.items.len, aur.items.len }) catch "";
    setPageHead(a, "Paket Terpasang", sub);
    const box = beginRows(a);
    if (total == 0) {
        if (a.query().len > 0) {
            makeEmpty(box, "Tidak ada paket terpasang yang cocok", "Coba kata kunci lain.");
        } else {
            makeEmpty(box, "Belum ada data paket terpasang", "Klik Muat Ulang untuk memuat daftar paket.");
        }
        return;
    }
    const limit: usize = 400;
    var i: usize = 0;
    var j: usize = 0;
    var placed: usize = 0;
    while ((i < repo.items.len or j < aur.items.len) and placed < limit) {
        var pick_repo = false;
        if (i >= repo.items.len) {
            pick_repo = false;
        } else if (j >= aur.items.len) {
            pick_repo = true;
        } else {
            pick_repo = std.mem.order(u8, repo.items[i].name, aur.items[j].name) != .gt;
        }
        if (pick_repo) {
            const pkg = &repo.items[i];
            i += 1;
            if (!installedMatches(a, pkg)) continue;
            addPkgRow(a, box, pkg.name, .repo, "repo", "repo", pkg.version, "Paket repo resmi terpasang", true, .remove, false);
            placed += 1;
        } else {
            const pkg = &aur.items[j];
            j += 1;
            if (!installedMatches(a, pkg)) continue;
            addPkgRow(a, box, pkg.name, .aur, "AUR", "aur", pkg.version, "Paket AUR terpasang", true, .remove, false);
            placed += 1;
        }
    }
    if (placed < total) {
        var buf: [120]u8 = undefined;
        const s = std.fmt.bufPrint(&buf, "Menampilkan {d} dari {d} paket. Persempit dengan pencarian.", .{ placed, total }) catch "";
        const note = makeLabel(s, "pkg-desc");
        setMargins(note, 6, 6, 4, 4);
        boxAppend(box, note);
    }
}

fn addWarnCard(box: *c.GtkWidget, text: []const u8) void {
    const l = makeLabel(text, "update-warn");
    c.gtk_label_set_xalign(@ptrCast(l), 0.0);
    c.gtk_label_set_wrap(@ptrCast(l), 1);
    c.gtk_label_set_max_width_chars(@ptrCast(l), 86);
    boxAppend(box, l);
}

fn renderUpdates(a: *App) void {
    const repo = &a.updates_repo;
    const aur = &a.updates_aur;
    var total: usize = 0;
    for (repo.items) |*u| {
        const fake = Pkg{ .name = u.name, .version = u.new_version, .desc = "", .repo = @constCast(""), .source = u.source };
        if (p.matchesQuery(&fake, a.query())) total += 1;
    }
    for (aur.items) |*u| {
        const fake = Pkg{ .name = u.name, .version = u.new_version, .desc = "", .repo = @constCast(""), .source = u.source };
        if (p.matchesQuery(&fake, a.query())) total += 1;
    }
    var sub_buf: [220]u8 = undefined;
    const sub = if (a.isRefreshing() and total == 0)
        "Memeriksa update..."
    else if (total == 0)
        "Semua paket sudah yang terbaru."
    else
        std.fmt.bufPrint(&sub_buf, "{d} update tersedia ({d} repo resmi, {d} AUR). Klik Update atau Update Semua.", .{ total, repo.items.len, aur.items.len }) catch "";
    setPageHead(a, "Update Tersedia", sub);
    const box = beginRows(a);
    if (a.restart_required) {
        if (restartWarningMessage(a)) |w| {
            defer a.alloc.free(w);
            addWarnCard(box, w);
        }
    }
    if (total > 0) {
        if (collectImportantUpdates(a)) |imp| {
            defer a.alloc.free(imp);
            if (std.fmt.allocPrint(a.alloc, "Perhatian: update ini termasuk paket penting ({s}). Restart disarankan setelah update selesai.", .{imp})) |warn| {
                defer a.alloc.free(warn);
                addWarnCard(box, warn);
            } else |_| {}
        }
    }
    if (total == 0) {
        makeEmpty(box, "Sistem sudah terbaru", if (a.query().len > 0) "Tidak ada update yang cocok dengan pencarian." else "Tidak ada update repo resmi maupun AUR saat ini.");
        return;
    }
    const limit: usize = 300;
    var placed: usize = 0;
    for (repo.items) |*u| {
        if (placed >= limit) break;
        const fake = Pkg{ .name = u.name, .version = u.new_version, .desc = "", .repo = @constCast(""), .source = u.source };
        if (!p.matchesQuery(&fake, a.query())) continue;
        const desc = std.fmt.allocPrint(a.alloc, "{s}  ->  {s}", .{ u.old_version, u.new_version }) catch u.new_version;
        defer if (desc.ptr != u.new_version.ptr) a.alloc.free(desc);
        addPkgRow(a, box, u.name, .repo, "repo", "repo", u.new_version, desc, true, .update_one, packageImportance(u.name) != .none);
        placed += 1;
    }
    for (aur.items) |*u| {
        if (placed >= limit) break;
        const fake = Pkg{ .name = u.name, .version = u.new_version, .desc = "", .repo = @constCast(""), .source = u.source };
        if (!p.matchesQuery(&fake, a.query())) continue;
        const desc = std.fmt.allocPrint(a.alloc, "{s}  ->  {s}", .{ u.old_version, u.new_version }) catch u.new_version;
        defer if (desc.ptr != u.new_version.ptr) a.alloc.free(desc);
        addPkgRow(a, box, u.name, .aur, "AUR", "aur", u.new_version, desc, true, .update_one, packageImportance(u.name) != .none);
        placed += 1;
    }
}

fn progressPhaseText(a: *const App) []const u8 {
    return switch (a.progress_phase) {
        .idle, .prepare => "Menyiapkan transaksi...",
        .downloading => if (a.progress_op == .remove) "Memproses paket..." else "Mengunduh paket...",
        .installing => if (a.progress_op == .remove) "Menghapus paket..." else "Memasang paket...",
        .done => "Selesai.",
        .failed => "Gagal.",
    };
}

fn renderInstalasi(a: *App) void {
    var sub_buf: [160]u8 = undefined;
    const sub = if (a.busy)
        std.fmt.bufPrint(&sub_buf, "Transaksi berjalan · {d} transaksi tercatat", .{a.txns.items.len}) catch "Transaksi berjalan"
    else
        std.fmt.bufPrint(&sub_buf, "{d} transaksi tercatat di sesi ini", .{a.txns.items.len}) catch "";
    setPageHead(a, "Instalasi & Progres", sub);
    const box = beginRows(a);

    var active_name_buf: [200]u8 = undefined;
    const active_name: []const u8 = if (a.active_txn) |ti| blk: {
        if (ti >= a.txns.items.len) break :blk "Transaksi";
        const t = &a.txns.items[ti];
        if (t.kind == .update_all) break :blk t.name;
        break :blk std.fmt.bufPrint(&active_name_buf, "{s} {s}", .{ txnKindText(t.kind), t.name }) catch t.name;
    } else "Transaksi";
    var head_buf: [240]u8 = undefined;
    const head_text = if (a.busy)
        std.fmt.bufPrint(&head_buf, "Sedang berjalan: {s}", .{active_name}) catch "Sedang berjalan"
    else
        "Tidak ada proses berjalan";
    var detail_buf: [220]u8 = undefined;
    const detail_text = if (a.busy)
        std.fmt.bufPrint(&detail_buf, "{s} ({d}%)", .{ progressPhaseText(a), a.progress_percent }) catch "Proses berjalan..."
    else
        "Mulai install, hapus, atau update dari halaman Katalog, AUR, Terpasang, atau Update. Progres dan riwayat transaksi tampil di sini.";

    const card = makeBox(c.GTK_ORIENTATION_VERTICAL, 5, "about-card");
    setMargins(card, 6, 8, 4, 4);
    const hl = makeLabel(head_text, "pkg-name");
    c.gtk_label_set_xalign(@ptrCast(hl), 0.0);
    boxAppend(card, hl);
    const dl = makeLabel(detail_text, "pkg-desc");
    c.gtk_label_set_xalign(@ptrCast(dl), 0.0);
    c.gtk_label_set_wrap(@ptrCast(dl), 1);
    c.gtk_label_set_max_width_chars(@ptrCast(dl), 86);
    boxAppend(card, dl);
    boxAppend(box, card);

    const hist_title = makeLabel("Riwayat Transaksi", "pkg-name");
    c.gtk_label_set_xalign(@ptrCast(hist_title), 0.0);
    setMargins(hist_title, 8, 2, 4, 4);
    boxAppend(box, hist_title);

    if (a.txns.items.len == 0) {
        const empty = makeLabel("Belum ada transaksi. Riwayat install, hapus, dan update akan muncul di sini.", "pkg-desc");
        c.gtk_label_set_xalign(@ptrCast(empty), 0.0);
        c.gtk_label_set_wrap(@ptrCast(empty), 1);
        setMargins(empty, 2, 6, 4, 4);
        boxAppend(box, empty);
        return;
    }

    var i = a.txns.items.len;
    while (i > 0) {
        i -= 1;
        const t = &a.txns.items[i];
        const row = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 10, "pkg-row");
        rowAppend(row, makeBadge(txnStatusText(t.status), txnStatusClass(t.status)));
        const col = makeBox(c.GTK_ORIENTATION_VERTICAL, 2, null);
        c.gtk_widget_set_hexpand(col, 1);
        var title_buf: [256]u8 = undefined;
        const title = if (t.kind == .update_all)
            t.name
        else
            std.fmt.bufPrint(&title_buf, "{s} {s}", .{ txnKindText(t.kind), t.name }) catch t.name;
        const tl = makeLabel(title, "pkg-name");
        c.gtk_label_set_xalign(@ptrCast(tl), 0.0);
        boxAppend(col, tl);
        if (t.detail) |d| {
            const det_l = makeLabel(d, "pkg-desc");
            c.gtk_label_set_xalign(@ptrCast(det_l), 0.0);
            c.gtk_label_set_ellipsize(@ptrCast(det_l), c.PANGO_ELLIPSIZE_END);
            c.gtk_label_set_max_width_chars(@ptrCast(det_l), 86);
            boxAppend(col, det_l);
        }
        rowAppend(row, col);
        boxAppend(box, row);
    }
}

fn renderLog(a: *App) void {
    var sub_buf: [160]u8 = undefined;
    const sub = std.fmt.bufPrint(&sub_buf, "{d} catatan aktivitas terakhir", .{a.logs.items.len}) catch "";
    setPageHead(a, "Aktivitas", sub);
    const box = beginRows(a);
    if (a.logs.items.len == 0) {
        makeEmpty(box, "Belum ada aktivitas", "Log refresh, pemasangan, penghapusan, dan update akan muncul di sini.");
        return;
    }
    var idx = a.logs.items.len;
    while (idx > 0) {
        idx -= 1;
        const line = makeLabel(a.logs.items[idx], "log-line");
        c.gtk_label_set_xalign(@ptrCast(line), 0.0);
        c.gtk_label_set_wrap(@ptrCast(line), 1);
        c.gtk_label_set_selectable(@ptrCast(line), 1);
        c.gtk_label_set_max_width_chars(@ptrCast(line), 96);
        boxAppend(box, line);
    }
}

fn renderAbout(a: *App) void {
    setPageHead(a, "Tentang RyuMart", "Toko aplikasi Arch Linux berbasis Zig + GTK4, tanpa Flatpak.");
    const box = beginRows(a);
    const card = makeBox(c.GTK_ORIENTATION_VERTICAL, 10, "about-card");
    setMargins(card, 8, 8, 2, 2);
    boxAppend(card, makeLabel("RyuMart", "about-title"));
    boxAppend(card, makeLabel("Versi 0.2.0 · Zig 0.17 · GTK4", "pkg-desc"));
    const lines = [_][]const u8{
        "Katalog paket dari repo resmi Arch Linux (core, extra, multilib, testing) dan AUR lewat paru.",
        "Fitur: pencarian cepat, filter kategori, paket terpasang, halaman Instalasi dengan progress per paket + riwayat transaksi, cek update repo + AUR, update semua dengan progress per paket, peringatan restart untuk update penting, notifikasi update, dan autentikasi sudo lewat dialog GTK.",
        "Tidak memakai Flatpak, Snap, atau Electron. Backend berjalan asinkron lewat thread ringan supaya UI tetap responsif.",
        "Autentikasi sudo memakai helper ryumart-askpass yang menampilkan dialog kata sandi native GTK.",
    };
    for (lines) |line| {
        const l = makeLabel(line, "pkg-desc");
        c.gtk_label_set_xalign(@ptrCast(l), 0.0);
        c.gtk_label_set_wrap(@ptrCast(l), 1);
        c.gtk_label_set_max_width_chars(@ptrCast(l), 86);
        boxAppend(card, l);
    }
    const note = makeLabel("Catatan: operasi instalasi/update tetap memakai pacman dan paru di sistem kamu.", "pkg-ver");
    c.gtk_label_set_xalign(@ptrCast(note), 0.0);
    c.gtk_label_set_wrap(@ptrCast(note), 1);
    boxAppend(card, note);
    boxAppend(box, card);
}

fn render(a: *App) void {
    updateCounts(a);
    switch (a.page) {
        .catalog => renderCatalog(a),
        .aur => renderAur(a),
        .installed => renderInstalled(a),
        .instalasi => renderInstalasi(a),
        .updates => renderUpdates(a),
        .log => renderLog(a),
        .about => renderAbout(a),
    }
}

fn onActivate(application: ?*c.GtkApplication, _: ?*anyopaque) callconv(.c) void {
    if (g_app) |existing| {
        c.gtk_window_present(@ptrCast(existing.window));
        return;
    }
    buildUi(application orelse return);
}

fn installCss(win: *c.GtkWidget) void {
    const provider = c.gtk_css_provider_new();
    if (provider == null) return;
    const zcss = cstr(css);
    defer std.heap.c_allocator.free(zcss);
    c.gtk_css_provider_load_from_string(provider, zcss.ptr);
    const display = c.gtk_widget_get_display(win);
    c.gtk_style_context_add_provider_for_display(display, @ptrCast(provider), c.GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    c.g_object_unref(@ptrCast(provider));
}

fn buildUi(application: *c.GtkApplication) void {
    const alloc = std.heap.c_allocator;
    const win = c.gtk_application_window_new(application);
    c.gtk_window_set_title(@ptrCast(win), "RyuMart");
    c.gtk_window_set_default_size(@ptrCast(win), 1120, 760);
    c.gtk_window_set_icon_name(@ptrCast(win), "ryumart");
    installCss(win);
    _ = c.g_signal_connect_data(@ptrCast(win), "close-request", @ptrCast(&onMainClose), null, null, 0);

    const root = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 0, "root");
    c.gtk_window_set_child(@ptrCast(win), root);

    // Sidebar
    const sidebar = makeBox(c.GTK_ORIENTATION_VERTICAL, 4, "sidebar");
    c.gtk_widget_set_size_request(sidebar, 245, -1);
    const brand = makeLabel("RyuMart", "brand");
    c.gtk_label_set_xalign(@ptrCast(brand), 0.0);
    boxAppend(sidebar, brand);
    const brand_sub = makeLabel("Toko aplikasi Arch", "brand-sub");
    c.gtk_label_set_xalign(@ptrCast(brand_sub), 0.0);
    boxAppend(sidebar, brand_sub);

    const nav_names = [_][]const u8{ "Katalog", "AUR", "Terpasang", "Instalasi", "Update", "Aktivitas", "Tentang" };
    var nav_buttons: [page_count]*c.GtkWidget = undefined;
    for (nav_names, 0..) |nm, i| {
        const b = makeButton(nm, "nav-btn");
        c.gtk_widget_set_halign(b, c.GTK_ALIGN_FILL);
        connectClicked(b, onNavClicked, @ptrFromInt(i + 1));
        boxAppend(sidebar, b);
        nav_buttons[i] = b;
    }
    addClass(nav_buttons[0], "active");

    const spacer = makeBox(c.GTK_ORIENTATION_VERTICAL, 0, null);
    c.gtk_widget_set_vexpand(spacer, 1);
    boxAppend(sidebar, spacer);
    const sep = makeBox(c.GTK_ORIENTATION_VERTICAL, 0, "sidebar-sep");
    c.gtk_widget_set_size_request(sep, -1, 1);
    boxAppend(sidebar, sep);
    const counts_label = makeLabel("Terpasang: -   ·   Update: -", "counts");
    c.gtk_label_set_xalign(@ptrCast(counts_label), 0.0);
    c.gtk_label_set_wrap(@ptrCast(counts_label), 1);
    boxAppend(sidebar, counts_label);
    const foot = makeLabel("Repo resmi + AUR · Tanpa Flatpak", "side-foot");
    c.gtk_label_set_xalign(@ptrCast(foot), 0.0);
    c.gtk_label_set_wrap(@ptrCast(foot), 1);
    boxAppend(sidebar, foot);
    boxAppend(root, sidebar);

    // Content
    const content = makeBox(c.GTK_ORIENTATION_VERTICAL, 0, "content-area");
    c.gtk_widget_set_hexpand(content, 1);
    boxAppend(root, content);

    const topbar = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 8, "topbar");
    const search_entry = c.gtk_search_entry_new();
    c.gtk_search_entry_set_placeholder_text(@ptrCast(search_entry), "Cari paket di repo resmi atau AUR...");
    c.gtk_widget_set_hexpand(search_entry, 1);
    _ = c.g_signal_connect_data(@ptrCast(search_entry), "search-changed", @ptrCast(&onSearchChanged), null, null, 0);
    boxAppend(topbar, search_entry);
    const refresh_btn = makeButton("Muat Ulang", null);
    connectClicked(refresh_btn, onRefreshClicked, null);
    boxAppend(topbar, refresh_btn);
    const update_all_btn = makeButton("Update Semua", "suggested-action");
    c.gtk_widget_set_sensitive(update_all_btn, 0);
    connectClicked(update_all_btn, onUpdateAllClicked, null);
    boxAppend(topbar, update_all_btn);
    boxAppend(content, topbar);

    const notice_bar = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 0, "notice");
    const notice_label = makeLabel("", null);
    c.gtk_label_set_xalign(@ptrCast(notice_label), 0.0);
    c.gtk_label_set_wrap(@ptrCast(notice_label), 1);
    c.gtk_widget_set_hexpand(notice_label, 1);
    boxAppend(notice_bar, notice_label);
    c.gtk_widget_set_visible(notice_bar, 0);
    boxAppend(content, notice_bar);

    const progress_card = makeBox(c.GTK_ORIENTATION_VERTICAL, 8, "progress-card");
    const progress_head = makeBox(c.GTK_ORIENTATION_HORIZONTAL, 8, null);
    const progress_title = makeLabel("Update paket", "progress-title");
    c.gtk_label_set_xalign(@ptrCast(progress_title), 0.0);
    c.gtk_widget_set_hexpand(progress_title, 1);
    const progress_pct = makeLabel("0%", "progress-pct");
    boxAppend(progress_head, progress_title);
    boxAppend(progress_head, progress_pct);
    boxAppend(progress_card, progress_head);
    const progress_bar = c.gtk_progress_bar_new();
    addClass(progress_bar, "progress-item");
    c.gtk_progress_bar_set_show_text(@ptrCast(progress_bar), 0);
    c.gtk_widget_set_hexpand(progress_bar, 1);
    boxAppend(progress_card, progress_bar);
    const progress_status = makeLabel("Siap.", "progress-status");
    c.gtk_label_set_xalign(@ptrCast(progress_status), 0.0);
    boxAppend(progress_card, progress_status);
    const progress_scroll = c.gtk_scrolled_window_new();
    addClass(progress_scroll, "progress-scroll");
    c.gtk_scrolled_window_set_policy(@ptrCast(progress_scroll), c.GTK_POLICY_NEVER, c.GTK_POLICY_AUTOMATIC);
    c.gtk_scrolled_window_set_propagate_natural_height(@ptrCast(progress_scroll), 1);
    c.gtk_scrolled_window_set_max_content_height(@ptrCast(progress_scroll), 190);
    boxAppend(progress_card, progress_scroll);
    const progress_list = makeBox(c.GTK_ORIENTATION_VERTICAL, 4, "progress-list");
    c.gtk_scrolled_window_set_child(@ptrCast(progress_scroll), progress_list);
    c.gtk_widget_set_visible(progress_card, 0);
    boxAppend(content, progress_card);

    const head = makeBox(c.GTK_ORIENTATION_VERTICAL, 2, "page-head");
    const page_title = makeLabel("Katalog Repo Resmi", "page-title");
    c.gtk_label_set_xalign(@ptrCast(page_title), 0.0);
    const page_subtitle = makeLabel("", "page-sub");
    c.gtk_label_set_xalign(@ptrCast(page_subtitle), 0.0);
    c.gtk_label_set_wrap(@ptrCast(page_subtitle), 1);
    boxAppend(head, page_title);
    boxAppend(head, page_subtitle);
    boxAppend(content, head);

    // Category chips (wrap to multiple rows)
    const chips_flow = c.gtk_flow_box_new();
    addClass(chips_flow, "chips-flow");
    c.gtk_flow_box_set_selection_mode(@ptrCast(chips_flow), c.GTK_SELECTION_NONE);
    c.gtk_flow_box_set_homogeneous(@ptrCast(chips_flow), 0);
    c.gtk_flow_box_set_min_children_per_line(@ptrCast(chips_flow), 1);
    c.gtk_flow_box_set_max_children_per_line(@ptrCast(chips_flow), p.categories.len);
    c.gtk_flow_box_set_row_spacing(@ptrCast(chips_flow), 6);
    c.gtk_flow_box_set_column_spacing(@ptrCast(chips_flow), 6);
    var chip_buttons: [p.categories.len]*c.GtkWidget = undefined;
    for (p.categories, 0..) |cat, i| {
        const btn = makeButton(p.categoryLabel(cat), "chip");
        if (cat == .all) addClass(btn, "active");
        connectClicked(btn, onChipClicked, @ptrFromInt(i + 1));
        c.gtk_flow_box_append(@ptrCast(chips_flow), btn);
        chip_buttons[i] = btn;
    }
    boxAppend(content, chips_flow);

    // Package list scroll
    const list_scroll = c.gtk_scrolled_window_new();
    addClass(list_scroll, "rows-scroll");
    c.gtk_scrolled_window_set_policy(@ptrCast(list_scroll), c.GTK_POLICY_NEVER, c.GTK_POLICY_AUTOMATIC);
    c.gtk_widget_set_vexpand(list_scroll, 1);
    c.gtk_widget_set_hexpand(list_scroll, 1);
    boxAppend(content, list_scroll);

    const status_label = makeLabel("Siap", "status");
    c.gtk_label_set_xalign(@ptrCast(status_label), 0.0);
    c.gtk_label_set_ellipsize(@ptrCast(status_label), c.PANGO_ELLIPSIZE_END);
    boxAppend(content, status_label);

    const state = alloc.create(App) catch return;
    state.* = .{
        .alloc = alloc,
        .window = win,
        .nav_buttons = nav_buttons,
        .search_entry = search_entry,
        .refresh_btn = refresh_btn,
        .update_all_btn = update_all_btn,
        .counts_label = counts_label,
        .notice_bar = notice_bar,
        .notice_label = notice_label,
        .progress_card = progress_card,
        .progress_title = progress_title,
        .progress_pct = progress_pct,
        .progress_bar = progress_bar,
        .progress_status = progress_status,
        .progress_scroll = progress_scroll,
        .progress_list = progress_list,
        .page_title = page_title,
        .page_subtitle = page_subtitle,
        .chips_flow = chips_flow,
        .chip_buttons = chip_buttons,
        .list_scroll = list_scroll,
        .status_label = status_label,
        .installed_map = std.StringHashMap(Source).init(alloc),
    };
    g_app = state;

    c.gtk_window_present(@ptrCast(win));
    if (g_start_query) |q| {
        if (q.len > 0) {
            const zq = cstr(q);
            defer std.heap.c_allocator.free(zq);
            if (q.len > 255) {
                var clipped: [256]u8 = undefined;
                @memcpy(clipped[0..255], q[0..255]);
                const zc = cstr(clipped[0..255]);
                defer std.heap.c_allocator.free(zc);
                c.gtk_editable_set_text(@ptrCast(search_entry), zc.ptr);
            } else {
                c.gtk_editable_set_text(@ptrCast(search_entry), zq.ptr);
            }
        }
    }
    startRefresh(state);
    if (g_start_page) |pg| switchPage(state, pg);
    _ = c.gtk_widget_grab_focus(search_entry);
}

fn setupAskpassEnv() void {
    var buf: [4096]u8 = undefined;
    const n = c.readlink("/proc/self/exe", @ptrCast(&buf), buf.len);
    if (n > 0) {
        const exe = buf[0..@intCast(n)];
        if (std.fs.path.dirname(exe)) |dir| {
            const path = std.fmt.allocPrintSentinel(std.heap.c_allocator, "{s}/ryumart-askpass", .{dir}, 0) catch return;
            defer std.heap.c_allocator.free(path);
            if (c.access(path.ptr, c.X_OK) == 0) {
                _ = c.setenv("SUDO_ASKPASS", path.ptr, 1);
                return;
            }
        }
    }
    if (c.getenv("HOME")) |home_ptr| {
        const home = std.mem.span(home_ptr);
        const path = std.fmt.allocPrintSentinel(std.heap.c_allocator, "{s}/.local/bin/ryumart-askpass", .{home}, 0) catch return;
        defer std.heap.c_allocator.free(path);
        _ = c.setenv("SUDO_ASKPASS", path.ptr, 1);
        return;
    }
    _ = c.setenv("SUDO_ASKPASS", "/usr/local/bin/ryumart-askpass", 1);
}

fn parseCli(args: []const [*:0]const u8) void {
    var i: usize = 1;
    while (i < args.len) : (i += 1) {
        const arg = std.mem.span(args[i]);
        if (std.mem.eql(u8, arg, "--page") and i + 1 < args.len) {
            i += 1;
            const val = std.mem.span(args[i]);
            if (std.mem.eql(u8, val, "catalog") or std.mem.eql(u8, val, "katalog")) g_start_page = .catalog else if (std.mem.eql(u8, val, "aur")) g_start_page = .aur else if (std.mem.eql(u8, val, "installed") or std.mem.eql(u8, val, "terpasang")) g_start_page = .installed else if (std.mem.eql(u8, val, "instalasi") or std.mem.eql(u8, val, "install")) g_start_page = .instalasi else if (std.mem.eql(u8, val, "updates") or std.mem.eql(u8, val, "update")) g_start_page = .updates else if (std.mem.eql(u8, val, "log") or std.mem.eql(u8, val, "aktivitas")) g_start_page = .log else if (std.mem.eql(u8, val, "about") or std.mem.eql(u8, val, "tentang")) g_start_page = .about;
        } else if (std.mem.eql(u8, arg, "--query") and i + 1 < args.len) {
            i += 1;
            g_start_query = std.mem.span(args[i]);
        }
    }
}

pub fn main(init: std.process.Init) void {
    setupAskpassEnv();
    const args = init.minimal.args.vector;
    var arg_slices: [64][*:0]const u8 = undefined;
    const nargs = @min(args.len, arg_slices.len);
    for (0..nargs) |i| arg_slices[i] = args[i];
    parseCli(arg_slices[0..nargs]);
    const application = c.gtk_application_new("id.topi.RyuMart", c.G_APPLICATION_DEFAULT_FLAGS);
    if (application == null) return;
    _ = c.g_signal_connect_data(@ptrCast(application), "activate", @ptrCast(&onActivate), null, null, 0);
    _ = c.g_application_run(@ptrCast(application), 0, null);
    c.g_object_unref(@ptrCast(application));
    if (g_app) |a| {
        if (a.aur_timer_id != 0) _ = c.g_source_remove(a.aur_timer_id);
        freeActionCtxs(a);
        if (a.aur_error) |e| a.alloc.free(e);
        a.installed_map.deinit();
        deinitPkgList(a, &a.repo_pkgs);
        deinitPkgList(a, &a.aur_pkgs);
        deinitPkgList(a, &a.installed_repo);
        deinitPkgList(a, &a.installed_aur);
        deinitUpdateList(a, &a.updates_repo);
        deinitUpdateList(a, &a.updates_aur);
        clearProgressItems(a);
        a.progress_items.deinit(a.alloc);
        for (a.txns.items) |t| freeTxn(a, t);
        a.txns.deinit(a.alloc);
        a.progress_line.deinit(a.alloc);
        clearRestartState(a);
        a.restart_reasons.deinit(a.alloc);
        for (a.logs.items) |line| a.alloc.free(line);
        a.logs.deinit(a.alloc);
        a.action_ctxs.deinit(a.alloc);
        clearConfirm(a);
        freePendingAfterLock(a);
        a.alloc.destroy(a);
        g_app = null;
    }
}

test {
    _ = @import("parsers.zig");
}
