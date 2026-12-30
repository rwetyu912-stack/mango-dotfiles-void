const std = @import("std");
const c = @import("c");

var g_prompt: []const u8 = "RyuMart membutuhkan kata sandi sudo:";
var g_app: ?*c.GtkApplication = null;
var g_entry: ?*c.GtkWidget = null;
var g_ok: bool = false;

const css =
    \\* { font-family: "JetBrainsMono Nerd Font", "Noto Sans", sans-serif; font-size: 13px; }
    \\window { background-color: #202030; color: #A6ADC8; }
    \\.ap-title { font-size: 16px; font-weight: 700; color: #E8C07D; }
    \\.ap-msg { color: #A6ADC8; }
    \\entry { background-image: none; background-color: #1B1D2E; color: #CDD6F4; border: 1px solid #46485A; border-radius: 4px; padding: 8px 10px; min-height: 0; }
    \\entry:focus, entry:focus-within { border-color: #E8C07D; outline: none; box-shadow: none; }
    \\button { background-image: none; border-radius: 4px; padding: 7px 14px; min-height: 0; border: 1px solid #46485A; background-color: #2A2A3E; color: #CDD6F4; font-weight: 500; }
    \\button:hover { background-image: none; background-color: #34354D; }
    \\button.suggested { background-image: none; background-color: #E8C07D; color: #202030; border-color: #E8C07D; font-weight: 700; }
    \\button.suggested:hover { background-image: none; background-color: #F0CE91; border-color: #F0CE91; }
;

fn addClass(w: *c.GtkWidget, cl: []const u8) void {
    const z = std.heap.c_allocator.dupeSentinel(u8, cl, 0) catch return;
    defer std.heap.c_allocator.free(z);
    c.gtk_widget_add_css_class(w, z.ptr);
}

fn makeLabel(text: []const u8, cl: ?[]const u8) *c.GtkWidget {
    const z = std.heap.c_allocator.dupeSentinel(u8, text, 0) catch return c.gtk_label_new("");
    defer std.heap.c_allocator.free(z);
    const w = c.gtk_label_new(z.ptr);
    if (cl) |x| addClass(w, x);
    return w;
}

fn makeButton(text: []const u8, cl: ?[]const u8) *c.GtkWidget {
    const z = std.heap.c_allocator.dupeSentinel(u8, text, 0) catch return c.gtk_button_new_with_label("");
    defer std.heap.c_allocator.free(z);
    const w = c.gtk_button_new_with_label(z.ptr);
    if (cl) |x| addClass(w, x);
    return w;
}

fn onActivate(application: ?*c.GtkApplication, _: ?*anyopaque) callconv(.c) void {
    const app = application orelse return;
    g_app = app;
    const win = c.gtk_application_window_new(app);
    c.gtk_window_set_title(@ptrCast(win), "Autentikasi RyuMart");
    c.gtk_window_set_default_size(@ptrCast(win), 440, 180);
    c.gtk_window_set_resizable(@ptrCast(win), 0);
    c.gtk_window_set_icon_name(@ptrCast(win), "ryumart");

    const provider = c.gtk_css_provider_new();
    if (provider != null) {
        const zcss = std.heap.c_allocator.dupeSentinel(u8, css, 0) catch null;
        if (zcss) |z| {
            c.gtk_css_provider_load_from_string(provider, z.ptr);
            std.heap.c_allocator.free(z);
        }
        c.gtk_style_context_add_provider_for_display(c.gtk_widget_get_display(win), @ptrCast(provider), c.GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
        c.g_object_unref(@ptrCast(provider));
    }

    const box = c.gtk_box_new(c.GTK_ORIENTATION_VERTICAL, 10);
    c.gtk_widget_set_margin_top(box, 18);
    c.gtk_widget_set_margin_bottom(box, 14);
    c.gtk_widget_set_margin_start(box, 18);
    c.gtk_widget_set_margin_end(box, 18);

    const title = makeLabel("Autentikasi sudo", "ap-title");
    c.gtk_label_set_xalign(@ptrCast(title), 0.0);
    c.gtk_box_append(@ptrCast(box), title);

    const msg = makeLabel(g_prompt, "ap-msg");
    c.gtk_label_set_xalign(@ptrCast(msg), 0.0);
    c.gtk_label_set_wrap(@ptrCast(msg), 1);
    c.gtk_label_set_max_width_chars(@ptrCast(msg), 48);
    c.gtk_box_append(@ptrCast(box), msg);

    const entry = c.gtk_password_entry_new();
    c.gtk_widget_set_hexpand(entry, 1);
    c.gtk_editable_set_text(@ptrCast(entry), "");
    _ = c.g_signal_connect_data(@ptrCast(entry), "activate", @ptrCast(&onSubmit), null, null, 0);
    c.gtk_box_append(@ptrCast(box), entry);
    g_entry = entry;

    const btns = c.gtk_box_new(c.GTK_ORIENTATION_HORIZONTAL, 8);
    c.gtk_widget_set_halign(btns, c.GTK_ALIGN_END);
    const cancel = makeButton("Batal", null);
    _ = c.g_signal_connect_data(@ptrCast(cancel), "clicked", @ptrCast(&onCancel), null, null, 0);
    const ok = makeButton("Lanjut", "suggested");
    _ = c.g_signal_connect_data(@ptrCast(ok), "clicked", @ptrCast(&onSubmit), null, null, 0);
    c.gtk_box_append(@ptrCast(btns), cancel);
    c.gtk_box_append(@ptrCast(btns), ok);
    c.gtk_box_append(@ptrCast(box), btns);

    c.gtk_window_set_child(@ptrCast(win), box);
    _ = c.g_signal_connect_data(@ptrCast(win), "close-request", @ptrCast(&onClose), null, null, 0);
    c.gtk_window_present(@ptrCast(win));
    _ = c.gtk_widget_grab_focus(entry);
}

fn writeStdout(text: []const u8) void {
    if (text.len == 0) return;
    var off: usize = 0;
    while (off < text.len) {
        const n = c.write(1, text.ptr + off, text.len - off);
        if (n <= 0) break;
        off += @intCast(n);
    }
}

fn onClose(_: ?*c.GtkWindow, _: ?*anyopaque) callconv(.c) c.gboolean {
    g_ok = false;
    if (g_app) |app| c.g_application_quit(@ptrCast(app));
    return 1;
}

fn quitWith(ok: bool) void {
    g_ok = ok;
    if (g_app) |app| c.g_application_quit(@ptrCast(app));
}

fn onCancel(_: ?*c.GtkButton, _: ?*anyopaque) callconv(.c) void {
    quitWith(false);
}

fn onSubmit(_: ?*c.GtkWidget, _: ?*anyopaque) callconv(.c) void {
    const entry = g_entry orelse return;
    const ptr = c.gtk_editable_get_text(@ptrCast(entry));
    if (ptr == null) return;
    const pass = std.mem.span(ptr);
    if (pass.len == 0) return;
    writeStdout(pass);
    writeStdout("\n");
    quitWith(true);
}

pub fn main(init: std.process.Init) void {
    const argv = init.minimal.args.vector;
    if (argv.len >= 2) {
        const arg = std.mem.span(argv[1]);
        if (arg.len > 0) g_prompt = arg;
    }
    const application = c.gtk_application_new("id.topi.RyuMartAskpass", c.G_APPLICATION_NON_UNIQUE);
    if (application == null) std.process.exit(1);
    _ = c.g_signal_connect_data(@ptrCast(application), "activate", @ptrCast(&onActivate), null, null, 0);
    _ = c.g_application_run(@ptrCast(application), 0, null);
    c.g_object_unref(@ptrCast(application));
    if (!g_ok) std.process.exit(1);
}
