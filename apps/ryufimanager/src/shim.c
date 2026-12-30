#include <gtk/gtk.h>
#include <gdk/gdkkeysyms.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <limits.h>
#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

/* ------------------------------------------------------------------ */
/* Callbacks implemented in Rust (core logic + filesystem orchestration) */
/* ------------------------------------------------------------------ */
extern void zig_start(void);
extern void zig_navigate_requested(const char *path);
extern void zig_cancel_path_edit(void);
extern void zig_back(void);
extern void zig_forward(void);
extern void zig_up(void);
extern void zig_home(void);
extern void zig_refresh(void);
extern void zig_rebuild_view(void);
extern void zig_hidden_toggled(int active);
extern void zig_filter_changed(const char *text);
extern void zig_place_clicked(int idx);
extern void zig_row_activated(int idx);
extern void zig_selection_changed(int idx);
extern void zig_activate_selected(void);
extern void zig_new_folder(void);
extern void zig_new_file(void);
extern void zig_rename(void);
extern void zig_copy(void);
extern void zig_cut(void);
extern void zig_paste(void);
extern int zig_has_clip(void);
extern int zig_selected_can_play(void);
extern void zig_play_selected(void);
extern int zig_selected_can_extract(void);
extern void zig_extract_selected(void);
extern void zig_extract_here(void);
extern int zig_row_path(int idx, char *out, size_t cap);
extern void zig_drop_files_to_row(const char **paths, int count, int row_idx, int move);
extern void zig_drop_files_to_place(const char **paths, int count, int place_idx, int move);
extern void zig_trash(void);
extern void zig_terminal(void);
extern int zig_prompt_ok(const char *text);
extern void zig_prompt_cancel(void);
extern void zig_show_properties(void);
extern void zig_properties_closed(void);

/* ------------------------------------------------------------------ */
/* Filesystem / process helpers exposed to Zig                        */
/* ------------------------------------------------------------------ */
typedef struct {
    int is_dir;
    int is_file;
    int is_link;
    long long size;
    long long mtime;
    unsigned int mode;
    unsigned int uid;
    unsigned int gid;
} FsInfo;

void *fs_opendir(const char *path) {
    return (void *)opendir(path);
}

const char *fs_readdir(void *handle) {
    DIR *dir = (DIR *)handle;
    if (!dir) return NULL;
    struct dirent *ent;
    while ((ent = readdir(dir)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0)
            continue;
        return ent->d_name;
    }
    return NULL;
}

void fs_closedir(void *handle) {
    DIR *dir = (DIR *)handle;
    if (dir) closedir(dir);
}

int fs_stat_info(const char *path, FsInfo *out) {
    if (!path || !out) return -1;
    struct stat lst;
    if (lstat(path, &lst) != 0) return -1;
    struct stat st = lst;
    int is_link = S_ISLNK(lst.st_mode) ? 1 : 0;
    if (is_link && stat(path, &st) != 0) st = lst;
    out->is_link = is_link;
    out->is_dir = S_ISDIR(st.st_mode) ? 1 : 0;
    out->is_file = S_ISREG(st.st_mode) ? 1 : 0;
    out->size = (long long)st.st_size;
    out->mtime = (long long)st.st_mtime;
    out->mode = (unsigned int)st.st_mode;
    out->uid = (unsigned int)st.st_uid;
    out->gid = (unsigned int)st.st_gid;
    return 0;
}

int fs_uid_name(unsigned int uid, char *out, size_t cap) {
    if (!out || cap == 0) return -1;
    struct passwd *pw = getpwuid((uid_t)uid);
    if (pw && pw->pw_name && pw->pw_name[0]) {
        snprintf(out, cap, "%s", pw->pw_name);
        return 0;
    }
    snprintf(out, cap, "%u", uid);
    return -1;
}

int fs_gid_name(unsigned int gid, char *out, size_t cap) {
    if (!out || cap == 0) return -1;
    struct group *gr = getgrgid((gid_t)gid);
    if (gr && gr->gr_name && gr->gr_name[0]) {
        snprintf(out, cap, "%s", gr->gr_name);
        return 0;
    }
    snprintf(out, cap, "%u", gid);
    return -1;
}

int fs_realpath(const char *path, char *out, size_t cap) {
    if (!path || !out || cap == 0) return -1;
    char *resolved = realpath(path, NULL);
    if (!resolved) return -1;
    size_t len = strlen(resolved);
    if (len + 1 > cap) {
        free(resolved);
        return -1;
    }
    memcpy(out, resolved, len + 1);
    free(resolved);
    return 0;
}

int fs_exists(const char *path) {
    struct stat st;
    return (path && lstat(path, &st) == 0) ? 1 : 0;
}

int fs_is_text(const char *path) {
    if (!path) return 0;
    FILE *f = fopen(path, "rb");
    if (!f) return 0;
    unsigned char buf[1024];
    size_t n = fread(buf, 1, sizeof(buf), f);
    fclose(f);
    if (n == 0) return 1;
    return memchr(buf, 0, n) == NULL ? 1 : 0;
}

int fs_getcwd(char *out, size_t cap) {
    if (!out || cap == 0) return -1;
    return getcwd(out, cap) ? 0 : -1;
}

const char *fs_home(void) {
    const char *home = getenv("HOME");
    return (home && home[0]) ? home : "/";
}

int fs_mkdir(const char *path) {
    if (!path) return -1;
    return mkdir(path, 0755) == 0 ? 0 : -1;
}

int fs_create_file(const char *path) {
    if (!path) return -1;
    int fd = open(path, O_WRONLY | O_CREAT | O_EXCL, 0644);
    if (fd < 0) return -1;
    close(fd);
    return 0;
}

int fs_rename_path(const char *old_path, const char *new_path) {
    if (!old_path || !new_path) return -1;
    return rename(old_path, new_path) == 0 ? 0 : -1;
}

int fs_trash(const char *path) {
    if (!path) return -1;
    GFile *file = g_file_new_for_path(path);
    GError *err = NULL;
    gboolean ok = g_file_trash(file, NULL, &err);
    if (!ok && err) {
        g_printerr("ryufimanager: trash: %s\n", err->message);
        g_error_free(err);
    }
    g_object_unref(file);
    return ok ? 0 : -1;
}

int fs_spawn_detached(const char *const *argv) {
    if (!argv) return -1;
    GError *err = NULL;
    gboolean ok = g_spawn_async(NULL, (gchar **)argv, NULL,
                                G_SPAWN_SEARCH_PATH, NULL, NULL, NULL, &err);
    if (!ok) {
        if (err) {
            g_printerr("ryufimanager: spawn: %s\n", err->message);
            g_error_free(err);
        }
        return -1;
    }
    return 0;
}

int fs_spawn_wait(const char *const *argv) {
    if (!argv) return -1;
    GError *err = NULL;
    gint status = 0;
    gboolean ok = g_spawn_sync(NULL, (gchar **)argv, NULL,
                               G_SPAWN_SEARCH_PATH, NULL, NULL, NULL, NULL,
                               &status, &err);
    if (!ok) {
        if (err) {
            g_printerr("ryufimanager: spawn: %s\n", err->message);
            g_error_free(err);
        }
        return -1;
    }
    if (!WIFEXITED(status) || WEXITSTATUS(status) != 0) return -1;
    return 0;
}

void fs_format_time(long long mtime, char *out, size_t cap) {
    if (!out || cap == 0) return;
    time_t t = (time_t)mtime;
    struct tm tmv;
    if (cap < 2 || localtime_r(&t, &tmv) == NULL) {
        out[0] = '-';
        if (cap > 1) out[1] = 0;
        return;
    }
    if (strftime(out, cap, "%Y-%m-%d %H:%M", &tmv) == 0) {
        out[0] = '-';
        out[1] = 0;
    }
}

/* ------------------------------------------------------------------ */
/* GTK UI                                                             */
/* ------------------------------------------------------------------ */
static GtkApplication *app = NULL;
static GtkWidget *window = NULL;
static GtkWidget *list_box = NULL;
static GtkWidget *flow_box = NULL;
static GtkWidget *view_stack = NULL;
static GtkWidget *view_btn = NULL;
static gboolean grid_mode = TRUE;
static GtkWidget *sidebar = NULL;
static GtkWidget *path_entry = NULL;
static GtkWidget *search_entry = NULL;
static GtkWidget *status_label = NULL;
static GtkWidget *total_label = NULL;
static GtkWidget *hidden_btn = NULL;
static GtkWidget *btn_back = NULL;
static GtkWidget *btn_forward = NULL;
static GtkWidget *btn_up = NULL;
static GtkWidget *prompt_window = NULL;
static GtkWidget *prompt_entry = NULL;
static GtkWidget *context_popover = NULL;
static GtkWidget *props_window = NULL;
static GtkWidget *prop_size_label = NULL;
static guint64 prop_pending_gen = 0;
static gboolean internal_drag_active = FALSE;

void ui_focus_list(void);
void ui_toggle_view(void);

static const char *css =
    /* Base */
    "window { background-color: #14151F; color: #CDD6F4; }\n"
    "headerbar { background-color: #171826; background-image: none;"
    " border-bottom: 1px solid #2A2C40; box-shadow: none;"
    " min-height: 32px; padding: 0 6px; }\n"
    "headerbar entry { padding: 2px 8px; border-radius: 7px; min-height: 0; }\n"
    "headerbar button { padding: 2px 6px; border-radius: 7px; min-height: 0; }\n"
    "headerbar button.image-button { padding: 2px; min-width: 26px; min-height: 26px; }\n"
    /* Entries */
    "entry { background: #1D1F2E; background-image: none; color: #CDD6F4;"
    " border: 1px solid #2A2C40; border-radius: 8px; box-shadow: none;"
    " padding: 5px 10px; }\n"
    "entry:focus { background: #1D2033; border-color: #E8C07D; }\n"
    "entry image { color: #8B93B0; }\n"
    /* Buttons: flat, rounded, gold accent on hover */
    "button { background: transparent; background-image: none; color: #CDD6F4;"
    " border: none; border-radius: 8px; box-shadow: none; text-shadow: none;"
    " padding: 5px 10px; }\n"
    "button:hover { background: #262A3F; background-image: none; color: #E8C07D; }\n"
    "button:active { background: #2B3350; background-image: none; color: #A0CAFD; }\n"
    "button:checked { background: #2B3350; background-image: none; color: #E8C07D; }\n"
    "button:disabled { background: transparent; background-image: none;"
    " color: #5A6994; }\n"
    "button.suggested-action { background: #E8C07D; background-image: none;"
    " color: #14151F; }\n"
    "button.suggested-action:hover { background: #F0D2A0; background-image: none;"
    " color: #14151F; }\n"
    /* File list */
    "list { background-color: #14151F; color: #CDD6F4; padding: 4px 2px; }\n"
    "list > row { padding: 6px 12px; border-radius: 7px; margin: 0 6px; }\n"
    "list > row:hover { background-color: #20222F; }\n"
    "list > row:selected { background-color: rgba(232, 192, 125, 0.14);"
    " color: #E8C07D; }\n"
    "list > row:selected:hover { background-color: rgba(232, 192, 125, 0.19); }\n"
    "row:selected .dim-icon { color: #E8C07D; }\n"
    /* File grid (ala GNOME Files, tanpa kartu berat) */
    ".file-grid { background-color: #14151F; padding: 10px 8px; }\n"
    ".file-grid > flowboxchild { min-width: 96px; padding: 0; border-radius: 10px;"
    " background-color: transparent; }\n"
    ".file-grid > flowboxchild:hover { background-color: rgba(255, 255, 255, 0.04); }\n"
    ".file-grid > flowboxchild:selected { background-color: rgba(232, 192, 125, 0.16);"
    " color: #E8C07D; }\n"
    ".file-grid > flowboxchild:selected:hover {"
    " background-color: rgba(232, 192, 125, 0.22); }\n"
    ".file-grid > flowboxchild:selected .grid-name { color: #E8C07D; }\n"
    ".grid-card { padding: 8px 4px; }\n"
    ".grid-name { font-size: 12px; }\n"
    /* Sidebar */
    ".sidebar { background-color: #10111B; border-right: 1px solid #2A2C40; }\n"
    ".sidebar row { padding: 7px 12px; border-radius: 8px; margin: 1px 6px; }\n"
    ".sidebar row:hover { background-color: #1E2030; }\n"
    ".sidebar row:selected { background-color: rgba(232, 192, 125, 0.14);"
    " color: #E8C07D; }\n"
    /* Dimmed text */
    ".dim { color: #7E86A5; font-size: 12px; }\n"
    ".dim-icon { color: #8B93B0; }\n"
    ".status { color: #7E86A5; font-size: 12px; }\n"
    /* Bottom action bar */
    ".actionbar { padding: 2px 8px; border-top: 1px solid #2A2C40;"
    " background-color: #171826; }\n"
    ".actionbar button { padding: 2px 7px; border-radius: 6px;"
    " font-size: 12px; min-height: 0; }\n"
    ".actionbar .status { font-size: 11px; }\n"
    /* Prompt dialog */
    ".prompt-window { background-color: #14151F; }\n"
    ".prompt-card { background: #1D1F2E; border: 1px solid #2A2C40;"
    " border-radius: 12px; padding: 18px; }\n"
    /* Properties dialog */
    ".props-window { background-color: #14151F; }\n"
    ".props-card { background: #1D1F2E; border: 1px solid #2A2C40;"
    " border-radius: 12px; padding: 16px; }\n"
    ".props-title { font-size: 15px; font-weight: 600; color: #CDD6F4; }\n"
    ".props-key { color: #7E86A5; font-size: 12px; }\n"
    ".props-value { color: #CDD6F4; font-size: 13px; }\n"
    /* Context menu */
    "popover > contents { background-color: #1D1F2E;"
    " border: 1px solid #2A2C40; border-radius: 10px; padding: 6px;"
    " box-shadow: none; }\n"
    "popover button { padding: 6px 12px; border-radius: 6px; }\n"
    "popover button label { color: #CDD6F4; }\n"
    "popover button:hover label { color: #E8C07D; }\n"
    "popover button:disabled { opacity: 1; }\n"
    "popover button:disabled label { color: #7E86A5; }\n"
    "popover separator { background: #2A2C40; min-height: 1px;"
    " margin: 4px 6px; }\n"
    /* Slim scrollbars */
    "scrollbar { background: transparent; }\n"
    "scrollbar slider { background: #2A2C40; border-radius: 4px;"
    " min-width: 6px; min-height: 20px; margin: 2px; }\n"
    "scrollbar slider:hover { background: #3D4059; }\n"
    /* Tooltip */
    "tooltip, tooltip.background { background-color: #1D1F2E;"
    " border-radius: 8px; }\n"
    "tooltip label { color: #CDD6F4; }\n"
    /* Paned separator */
    "paned > separator { background: transparent; min-width: 6px; }\n";

static void on_path_activate(GtkEntry *entry, gpointer data);
static void on_search_changed(GtkSearchEntry *entry, gpointer data);
static void on_hidden_toggled(GtkToggleButton *btn, gpointer data);
static void on_back_clicked(GtkButton *btn, gpointer data);
static void on_forward_clicked(GtkButton *btn, gpointer data);
static void on_up_clicked(GtkButton *btn, gpointer data);
static void on_home_clicked(GtkButton *btn, gpointer data);
static void on_refresh_clicked(GtkButton *btn, gpointer data);
static void on_new_folder_clicked(GtkButton *btn, gpointer data);
static void on_new_file_clicked(GtkButton *btn, gpointer data);
static void on_rename_clicked(GtkButton *btn, gpointer data);
static void on_copy_clicked(GtkButton *btn, gpointer data);
static void on_cut_clicked(GtkButton *btn, gpointer data);
static void on_paste_clicked(GtkButton *btn, gpointer data);
static void on_trash_clicked(GtkButton *btn, gpointer data);
static void on_terminal_clicked(GtkButton *btn, gpointer data);
static void on_place_activated(GtkListBox *box, GtkListBoxRow *row, gpointer data);
static void on_row_activated(GtkListBox *box, GtkListBoxRow *row, gpointer data);
static void on_row_selected(GtkListBox *box, GtkListBoxRow *row, gpointer data);
static gboolean on_key_pressed(GtkEventControllerKey *controller, guint keyval,
                               guint keycode, GdkModifierType state,
                               gpointer data);
static void on_prompt_activate(GtkEntry *entry, gpointer data);
static gboolean on_prompt_close_request(GtkWindow *win, gpointer data);
static gboolean on_prompt_key_pressed(GtkEventControllerKey *controller,
                                      guint keyval, guint keycode,
                                      GdkModifierType state, gpointer data);
static void on_prompt_cancel_clicked(GtkButton *btn, gpointer data);
static void on_prompt_ok_clicked(GtkButton *btn, gpointer data);
static char *grid_icon_name(const char *icon);

static GtkWidget *make_icon_button(const char *icon_name, const char *tooltip,
                                   GCallback cb) {
    GtkWidget *btn = gtk_button_new_from_icon_name(icon_name);
    if (tooltip) gtk_widget_set_tooltip_text(btn, tooltip);
    if (cb) g_signal_connect(btn, "clicked", cb, NULL);
    return btn;
}

static GtkWidget *make_text_button(const char *label, const char *tooltip,
                                   GCallback cb) {
    GtkWidget *btn = gtk_button_new_with_label(label);
    if (tooltip) gtk_widget_set_tooltip_text(btn, tooltip);
    if (cb) g_signal_connect(btn, "clicked", cb, NULL);
    return btn;
}

static GtkWidget *make_list_row(const char *icon_name, const char *text,
                                gboolean expand) {
    GtkWidget *row = gtk_list_box_row_new();
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    GtkWidget *img = gtk_image_new_from_icon_name(icon_name);
    gtk_image_set_pixel_size(GTK_IMAGE(img), 18);
    gtk_widget_add_css_class(img, "dim-icon");
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(label), 0.0f);
    gtk_label_set_ellipsize(GTK_LABEL(label), PANGO_ELLIPSIZE_END);
    if (expand) gtk_widget_set_hexpand(label, TRUE);
    gtk_box_append(GTK_BOX(box), img);
    gtk_box_append(GTK_BOX(box), label);
    gtk_list_box_row_set_child(GTK_LIST_BOX_ROW(row), box);
    return row;
}

static gboolean on_prompt_close_request(GtkWindow *win, gpointer data) {
    (void)data;
    if (prompt_window == GTK_WIDGET(win) && prompt_window != NULL) {
        prompt_window = NULL;
        prompt_entry = NULL;
        zig_prompt_cancel();
    }
    return FALSE;
}

static void close_prompt_now(gboolean notify_cancel) {
    if (!prompt_window) return;
    GtkWidget *w = prompt_window;
    prompt_window = NULL;
    prompt_entry = NULL;
    if (notify_cancel) zig_prompt_cancel();
    gtk_window_destroy(GTK_WINDOW(w));
}

static void prompt_accept(void) {
    if (!prompt_window || !prompt_entry) return;
    const char *text = gtk_editable_get_text(GTK_EDITABLE(prompt_entry));
    char *copy = g_strdup(text ? text : "");
    int should_close = zig_prompt_ok(copy);
    g_free(copy);
    if (should_close) close_prompt_now(FALSE);
}

static void on_prompt_activate(GtkEntry *entry, gpointer data) {
    (void)entry;
    (void)data;
    prompt_accept();
}

static void on_prompt_ok_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    prompt_accept();
}

static void on_prompt_cancel_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    close_prompt_now(TRUE);
}

static gboolean on_prompt_key_pressed(GtkEventControllerKey *controller,
                                      guint keyval, guint keycode,
                                      GdkModifierType state, gpointer data) {
    (void)controller;
    (void)keycode;
    (void)state;
    (void)data;
    if (keyval == GDK_KEY_Escape) {
        close_prompt_now(TRUE);
        return TRUE;
    }
    return FALSE;
}

void ui_show_prompt(const char *title, const char *initial, const char *ok_label) {
    if (prompt_window) close_prompt_now(TRUE);

    prompt_window = gtk_window_new();
    gtk_window_set_title(GTK_WINDOW(prompt_window), title ? title : "ryufimanager");
    gtk_window_set_transient_for(GTK_WINDOW(prompt_window), GTK_WINDOW(window));
    gtk_window_set_modal(GTK_WINDOW(prompt_window), TRUE);
    gtk_window_set_resizable(GTK_WINDOW(prompt_window), FALSE);
    gtk_window_set_default_size(GTK_WINDOW(prompt_window), 420, -1);
    gtk_widget_add_css_class(prompt_window, "prompt-window");
    g_signal_connect(prompt_window, "close-request",
                     G_CALLBACK(on_prompt_close_request), NULL);

    GtkWidget *outer = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_widget_set_margin_top(outer, 14);
    gtk_widget_set_margin_bottom(outer, 14);
    gtk_widget_set_margin_start(outer, 14);
    gtk_widget_set_margin_end(outer, 14);

    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 10);
    gtk_widget_add_css_class(box, "prompt-card");

    GtkWidget *label = gtk_label_new(title ? title : "Nama");
    gtk_label_set_xalign(GTK_LABEL(label), 0.0f);
    prompt_entry = gtk_entry_new();
    gtk_editable_set_text(GTK_EDITABLE(prompt_entry), initial ? initial : "");
    g_signal_connect(prompt_entry, "activate", G_CALLBACK(on_prompt_activate), NULL);
    gtk_box_append(GTK_BOX(box), label);
    gtk_box_append(GTK_BOX(box), prompt_entry);

    GtkWidget *buttons = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);
    gtk_widget_set_halign(buttons, GTK_ALIGN_END);
    gtk_widget_set_hexpand(buttons, TRUE);
    GtkWidget *cancel = gtk_button_new_with_label("Batal");
    GtkWidget *ok = gtk_button_new_with_label(ok_label ? ok_label : "OK");
    gtk_widget_add_css_class(ok, "suggested-action");
    g_signal_connect(cancel, "clicked", G_CALLBACK(on_prompt_cancel_clicked), NULL);
    g_signal_connect(ok, "clicked", G_CALLBACK(on_prompt_ok_clicked), NULL);
    gtk_box_append(GTK_BOX(buttons), cancel);
    gtk_box_append(GTK_BOX(buttons), ok);
    gtk_box_append(GTK_BOX(box), buttons);

    gtk_box_append(GTK_BOX(outer), box);
    gtk_window_set_child(GTK_WINDOW(prompt_window), outer);

    GtkEventController *kc = gtk_event_controller_key_new();
    g_signal_connect(kc, "key-pressed", G_CALLBACK(on_prompt_key_pressed), NULL);
    gtk_widget_add_controller(prompt_window, kc);

    gtk_window_present(GTK_WINDOW(prompt_window));
    gtk_widget_grab_focus(prompt_entry);
    gtk_editable_select_region(GTK_EDITABLE(prompt_entry), 0, -1);
}

static void close_props_now(void) {
    if (!props_window) {
        prop_size_label = NULL;
        prop_pending_gen = 0;
        return;
    }
    GtkWidget *w = props_window;
    props_window = NULL;
    prop_size_label = NULL;
    prop_pending_gen = 0;
    zig_properties_closed();
    gtk_window_destroy(GTK_WINDOW(w));
}

static gboolean on_props_close_request(GtkWindow *win, gpointer data) {
    (void)data;
    if (props_window == GTK_WIDGET(win)) {
        props_window = NULL;
        prop_size_label = NULL;
        prop_pending_gen = 0;
        zig_properties_closed();
    }
    return FALSE;
}

static gboolean on_props_key_pressed(GtkEventControllerKey *controller,
                                     guint keyval, guint keycode,
                                     GdkModifierType state, gpointer data) {
    (void)controller;
    (void)keycode;
    (void)state;
    (void)data;
    if (keyval == GDK_KEY_Escape) {
        close_props_now();
        return TRUE;
    }
    return FALSE;
}

static void on_props_close_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    close_props_now();
}

typedef struct {
    guint64 gen;
    char *text;
} PropSizeUpdate;

static gboolean apply_prop_size_update(gpointer data) {
    PropSizeUpdate *u = data;
    if (u->gen == prop_pending_gen && prop_size_label)
        gtk_label_set_text(GTK_LABEL(prop_size_label), u->text);
    g_free(u->text);
    g_free(u);
    return G_SOURCE_REMOVE;
}

void ui_set_prop_size_async(guint64 gen, const char *text) {
    PropSizeUpdate *u = g_new0(PropSizeUpdate, 1);
    u->gen = gen;
    u->text = g_strdup(text ? text : "");
    g_idle_add(apply_prop_size_update, u);
}

static void add_prop_row(GtkWidget *grid, int row, const char *key,
                         const char *value, GtkWidget **out_value) {
    GtkWidget *k = gtk_label_new(key);
    gtk_label_set_xalign(GTK_LABEL(k), 0.0f);
    gtk_widget_set_valign(k, GTK_ALIGN_START);
    gtk_widget_add_css_class(k, "props-key");
    GtkWidget *v = gtk_label_new(value ? value : "");
    gtk_label_set_xalign(GTK_LABEL(v), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(v), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(v), PANGO_WRAP_WORD_CHAR);
    gtk_label_set_max_width_chars(GTK_LABEL(v), 38);
    gtk_label_set_selectable(GTK_LABEL(v), TRUE);
    gtk_widget_set_size_request(v, 280, -1);
    gtk_widget_set_hexpand(v, TRUE);
    gtk_widget_add_css_class(v, "props-value");
    gtk_grid_attach(GTK_GRID(grid), k, 0, row, 1, 1);
    gtk_grid_attach(GTK_GRID(grid), v, 1, row, 1, 1);
    if (out_value) *out_value = v;
}

void ui_show_properties(const char *icon, const char *name,
                        const char *size_text, const char *type_text,
                        const char *perm_text, const char *owner_text,
                        const char *path_text, const char *mtime_text,
                        guint64 gen) {
    if (props_window) close_props_now();

    props_window = gtk_window_new();
    char *win_title = g_strdup_printf("Properties — %s", name ? name : "");
    gtk_window_set_title(GTK_WINDOW(props_window), win_title);
    g_free(win_title);
    gtk_window_set_transient_for(GTK_WINDOW(props_window), GTK_WINDOW(window));
    gtk_window_set_modal(GTK_WINDOW(props_window), TRUE);
    gtk_window_set_resizable(GTK_WINDOW(props_window), FALSE);
    gtk_window_set_default_size(GTK_WINDOW(props_window), 460, -1);
    gtk_widget_add_css_class(props_window, "props-window");
    g_signal_connect(props_window, "close-request",
                     G_CALLBACK(on_props_close_request), NULL);

    GtkWidget *outer = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_widget_set_margin_top(outer, 14);
    gtk_widget_set_margin_bottom(outer, 14);
    gtk_widget_set_margin_start(outer, 14);
    gtk_widget_set_margin_end(outer, 14);

    GtkWidget *card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 12);
    gtk_widget_add_css_class(card, "props-card");

    GtkWidget *head = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
    char *icon_name = grid_icon_name(icon);
    GtkWidget *img = gtk_image_new_from_icon_name(icon_name);
    g_free(icon_name);
    gtk_image_set_pixel_size(GTK_IMAGE(img), 48);
    gtk_widget_set_valign(img, GTK_ALIGN_CENTER);

    GtkWidget *title_label = gtk_label_new(name ? name : "");
    gtk_label_set_xalign(GTK_LABEL(title_label), 0.0f);
    gtk_label_set_ellipsize(GTK_LABEL(title_label), PANGO_ELLIPSIZE_END);
    gtk_label_set_max_width_chars(GTK_LABEL(title_label), 30);
    gtk_widget_set_hexpand(title_label, TRUE);
    gtk_widget_set_tooltip_text(title_label, name ? name : "");
    gtk_widget_add_css_class(title_label, "props-title");
    gtk_box_append(GTK_BOX(head), img);
    gtk_box_append(GTK_BOX(head), title_label);
    gtk_box_append(GTK_BOX(card), head);

    GtkWidget *grid = gtk_grid_new();
    gtk_grid_set_row_spacing(GTK_GRID(grid), 8);
    gtk_grid_set_column_spacing(GTK_GRID(grid), 14);
    GtkWidget *size_value = NULL;
    add_prop_row(grid, 0, "Ukuran", size_text, &size_value);
    add_prop_row(grid, 1, "Tipe", type_text, NULL);
    add_prop_row(grid, 2, "Izin", perm_text, NULL);
    add_prop_row(grid, 3, "Pemilik / Grup", owner_text, NULL);
    add_prop_row(grid, 4, "Lokasi", path_text, NULL);
    add_prop_row(grid, 5, "Diubah", mtime_text, NULL);
    gtk_box_append(GTK_BOX(card), grid);

    GtkWidget *buttons = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);
    gtk_widget_set_halign(buttons, GTK_ALIGN_END);
    gtk_widget_set_hexpand(buttons, TRUE);
    GtkWidget *close = gtk_button_new_with_label("Tutup");
    gtk_widget_add_css_class(close, "suggested-action");
    g_signal_connect(close, "clicked", G_CALLBACK(on_props_close_clicked), NULL);
    gtk_box_append(GTK_BOX(buttons), close);
    gtk_box_append(GTK_BOX(card), buttons);

    gtk_box_append(GTK_BOX(outer), card);
    gtk_window_set_child(GTK_WINDOW(props_window), outer);

    GtkEventController *kc = gtk_event_controller_key_new();
    g_signal_connect(kc, "key-pressed", G_CALLBACK(on_props_key_pressed), NULL);
    gtk_widget_add_controller(props_window, kc);

    prop_size_label = size_value;
    prop_pending_gen = gen;
    gtk_window_present(GTK_WINDOW(props_window));
    gtk_window_set_focus(GTK_WINDOW(props_window), close);
}

void ui_set_title(const char *title) {
    if (window && title) gtk_window_set_title(GTK_WINDOW(window), title);
}

void ui_set_path_text(const char *path) {
    if (path_entry && path) gtk_editable_set_text(GTK_EDITABLE(path_entry), path);
}

void ui_set_status(const char *text) {
    if (status_label) gtk_label_set_text(GTK_LABEL(status_label), text ? text : "");
}

static guint64 total_pending_gen = 0;

typedef struct {
    guint64 gen;
    char *text;
} TotalUpdate;

static gboolean apply_total_update(gpointer data) {
    TotalUpdate *u = data;
    if (u->gen == total_pending_gen && total_label)
        gtk_label_set_text(GTK_LABEL(total_label), u->text);
    g_free(u->text);
    g_free(u);
    return G_SOURCE_REMOVE;
}

void ui_set_total_loading(guint64 gen) {
    total_pending_gen = gen;
    if (total_label)
        gtk_label_set_text(GTK_LABEL(total_label), "Total: menghitung...");
}

void ui_set_total_size_async(guint64 gen, const char *text) {
    TotalUpdate *u = g_new0(TotalUpdate, 1);
    u->gen = gen;
    u->text = g_strdup(text ? text : "");
    g_idle_add(apply_total_update, u);
}

void ui_set_nav_state(int can_back, int can_forward, int can_up) {
    if (btn_back) gtk_widget_set_sensitive(btn_back, can_back ? TRUE : FALSE);
    if (btn_forward) gtk_widget_set_sensitive(btn_forward, can_forward ? TRUE : FALSE);
    if (btn_up) gtk_widget_set_sensitive(btn_up, can_up ? TRUE : FALSE);
}

void ui_focus_path_entry(void) {
    if (!path_entry) return;
    gtk_widget_grab_focus(path_entry);
    gtk_editable_select_region(GTK_EDITABLE(path_entry), 0, -1);
}

static GtkWidget *active_view(void) {
    return grid_mode ? flow_box : list_box;
}

static gint active_selection_index(void) {
    if (grid_mode) {
        if (!flow_box) return -1;
        GList *sel = gtk_flow_box_get_selected_children(GTK_FLOW_BOX(flow_box));
        gint idx = -1;
        if (sel) {
            idx = gtk_flow_box_child_get_index(GTK_FLOW_BOX_CHILD(sel->data));
            g_list_free(sel);
        }
        return idx;
    }
    if (!list_box) return -1;
    GtkListBoxRow *row = gtk_list_box_get_selected_row(GTK_LIST_BOX(list_box));
    return row ? gtk_list_box_row_get_index(row) : -1;
}

static void select_active_index(gint idx) {
    if (idx < 0) return;
    if (grid_mode) {
        if (!flow_box) return;
        GtkFlowBoxChild *child = gtk_flow_box_get_child_at_index(
            GTK_FLOW_BOX(flow_box), idx);
        if (child) gtk_flow_box_select_child(GTK_FLOW_BOX(flow_box), child);
    } else {
        if (!list_box) return;
        GtkListBoxRow *row = gtk_list_box_get_row_at_index(
            GTK_LIST_BOX(list_box), idx);
        if (row) gtk_list_box_select_row(GTK_LIST_BOX(list_box), row);
    }
}

static void update_view_button(void) {
    if (!view_btn) return;
    gtk_button_set_icon_name(
        GTK_BUTTON(view_btn),
        grid_mode ? "view-list-symbolic" : "view-grid-symbolic");
    gtk_widget_set_tooltip_text(
        view_btn,
        grid_mode ? "Ganti ke tampilan list (Ctrl+G)"
                  : "Ganti ke tampilan grid (Ctrl+G)");
}

void ui_toggle_view(void) {
    if (!list_box || !flow_box || !view_stack) return;
    gint keep = active_selection_index();
    grid_mode = !grid_mode;
    gtk_stack_set_visible_child_name(GTK_STACK(view_stack),
                                     grid_mode ? "grid" : "list");
    update_view_button();
    zig_rebuild_view();
    select_active_index(keep);
    ui_focus_list();
}

void ui_focus_list(void) {
    GtkWidget *view = active_view();
    if (view) gtk_widget_grab_focus(view);
}

void ui_toggle_hidden(void) {
    if (!hidden_btn) return;
    gboolean active = gtk_toggle_button_get_active(GTK_TOGGLE_BUTTON(hidden_btn));
    gtk_toggle_button_set_active(GTK_TOGGLE_BUTTON(hidden_btn), !active);
}

void ui_clear_places(void) {
    if (sidebar) gtk_list_box_remove_all(GTK_LIST_BOX(sidebar));
}

void ui_add_place(const char *icon, const char *label) {
    if (!sidebar) return;
    GtkWidget *row = make_list_row(icon, label, FALSE);
    gtk_list_box_append(GTK_LIST_BOX(sidebar), row);
}

void ui_clear_list(void) {
    if (list_box) gtk_list_box_remove_all(GTK_LIST_BOX(list_box));
    if (flow_box) gtk_flow_box_remove_all(GTK_FLOW_BOX(flow_box));
}

static int row_index_of(GtkWidget *row) {
    if (!row) return -1;
    if (GTK_IS_LIST_BOX_ROW(row))
        return gtk_list_box_row_get_index(GTK_LIST_BOX_ROW(row));
    if (GTK_IS_FLOW_BOX_CHILD(row))
        return gtk_flow_box_child_get_index(GTK_FLOW_BOX_CHILD(row));
    return -1;
}

static GdkContentProvider *on_row_drag_prepare(GtkDragSource *source, double x,
                                               double y, gpointer data) {
    (void)source;
    (void)x;
    (void)y;
    int idx = row_index_of(GTK_WIDGET(data));
    if (idx < 0) return NULL;
    char path[PATH_MAX];
    if (zig_row_path(idx, path, sizeof(path)) == 0) return NULL;
    GFile *file = g_file_new_for_path(path);
    GdkFileList *fl = gdk_file_list_new_from_array(&file, 1);
    g_object_unref(file);
    GValue val = G_VALUE_INIT;
    g_value_init(&val, GDK_TYPE_FILE_LIST);
    g_value_take_boxed(&val, fl);
    GdkContentProvider *provider = gdk_content_provider_new_for_value(&val);
    g_value_unset(&val);
    return provider;
}

static void on_row_drag_begin(GtkDragSource *source, GdkDrag *drag,
                              gpointer data) {
    (void)source;
    (void)drag;
    (void)data;
    internal_drag_active = TRUE;
}

static void on_row_drag_end(GtkDragSource *source, GdkDrag *drag,
                            gboolean delete_data, gpointer data) {
    (void)source;
    (void)drag;
    (void)delete_data;
    (void)data;
    internal_drag_active = FALSE;
}

static void attach_row_drag_source(GtkWidget *row) {
    GtkDragSource *src = gtk_drag_source_new();
    gtk_drag_source_set_actions(src, GDK_ACTION_COPY | GDK_ACTION_MOVE);
    g_signal_connect(src, "prepare", G_CALLBACK(on_row_drag_prepare), row);
    g_signal_connect(src, "drag-begin", G_CALLBACK(on_row_drag_begin), NULL);
    g_signal_connect(src, "drag-end", G_CALLBACK(on_row_drag_end), NULL);
    gtk_widget_add_controller(row, GTK_EVENT_CONTROLLER(src));
}

static const char **collect_drop_paths(const GValue *value, int *out_count) {
    *out_count = 0;
    if (!value || !G_VALUE_HOLDS(value, GDK_TYPE_FILE_LIST)) return NULL;
    GdkFileList *fl = g_value_get_boxed(value);
    if (!fl) return NULL;
    GSList *files = gdk_file_list_get_files(fl);
    if (!files) return NULL;
    guint n = g_slist_length(files);
    if (n == 0) return NULL;
    const char **paths = g_new0(const char *, n);
    guint i = 0;
    for (GSList *l = files; l && i < n; l = l->next) {
        GFile *f = G_FILE(l->data);
        char *p = g_file_get_path(f);
        if (p) paths[i++] = p;
    }
    if (i == 0) {
        g_free(paths);
        return NULL;
    }
    *out_count = (int)i;
    return paths;
}

static void free_drop_paths(const char **paths, int count) {
    for (int i = 0; i < count; i++) g_free((gpointer)paths[i]);
    g_free(paths);
}

static GtkFlowBoxChild *flow_child_at(GtkWidget *flow, double x, double y) {
    GtkWidget *picked = gtk_widget_pick(flow, x, y, GTK_PICK_DEFAULT);
    while (picked && picked != flow) {
        if (GTK_IS_FLOW_BOX_CHILD(picked))
            return GTK_FLOW_BOX_CHILD(picked);
        picked = gtk_widget_get_parent(picked);
    }
    return NULL;
}

static gboolean on_list_drop(GtkDropTarget *target, const GValue *value,
                             double x, double y, gpointer data) {
    (void)data;
    GtkWidget *view = gtk_event_controller_get_widget(GTK_EVENT_CONTROLLER(target));
    if (!view) return FALSE;
    int count = 0;
    const char **paths = collect_drop_paths(value, &count);
    if (!paths) return FALSE;
    int row_idx = -1;
    if (GTK_IS_FLOW_BOX(view)) {
        GtkFlowBoxChild *child = flow_child_at(view, x, y);
        if (child) row_idx = gtk_flow_box_child_get_index(child);
    } else if (GTK_IS_LIST_BOX(view)) {
        GtkListBoxRow *row = gtk_list_box_get_row_at_y(GTK_LIST_BOX(view),
                                                        (int)y);
        if (row) row_idx = gtk_list_box_row_get_index(row);
    }
    zig_drop_files_to_row(paths, count, row_idx,
                          internal_drag_active ? 1 : 0);
    free_drop_paths(paths, count);
    return TRUE;
}

static gboolean on_sidebar_drop(GtkDropTarget *target, const GValue *value,
                                double x, double y, gpointer data) {
    (void)target;
    (void)x;
    (void)data;
    if (!sidebar) return FALSE;
    GtkListBoxRow *row = gtk_list_box_get_row_at_y(GTK_LIST_BOX(sidebar),
                                                    (int)y);
    if (!row) return FALSE;
    int count = 0;
    const char **paths = collect_drop_paths(value, &count);
    if (!paths) return FALSE;
    zig_drop_files_to_place(paths, count, gtk_list_box_row_get_index(row),
                            internal_drag_active ? 1 : 0);
    free_drop_paths(paths, count);
    return TRUE;
}

static void add_list_row(const char *icon, const char *name,
                         const char *size_text, const char *mtime_text) {
    GtkWidget *row = gtk_list_box_row_new();
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);

    GtkWidget *img = gtk_image_new_from_icon_name(icon);
    gtk_image_set_pixel_size(GTK_IMAGE(img), 18);
    gtk_widget_add_css_class(img, "dim-icon");

    GtkWidget *name_label = gtk_label_new(name);
    gtk_label_set_xalign(GTK_LABEL(name_label), 0.0f);
    gtk_label_set_ellipsize(GTK_LABEL(name_label), PANGO_ELLIPSIZE_MIDDLE);
    gtk_widget_set_hexpand(name_label, TRUE);
    gtk_widget_set_tooltip_text(name_label, name);

    GtkWidget *size_label = gtk_label_new(size_text);
    gtk_widget_set_size_request(size_label, 90, -1);
    gtk_label_set_xalign(GTK_LABEL(size_label), 1.0f);
    gtk_widget_add_css_class(size_label, "dim");

    GtkWidget *mtime_label = gtk_label_new(mtime_text);
    gtk_widget_set_size_request(mtime_label, 140, -1);
    gtk_label_set_xalign(GTK_LABEL(mtime_label), 1.0f);
    gtk_widget_add_css_class(mtime_label, "dim");

    gtk_box_append(GTK_BOX(box), img);
    gtk_box_append(GTK_BOX(box), name_label);
    gtk_box_append(GTK_BOX(box), size_label);
    gtk_box_append(GTK_BOX(box), mtime_label);
    gtk_list_box_row_set_child(GTK_LIST_BOX_ROW(row), box);
    attach_row_drag_source(row);
    gtk_list_box_append(GTK_LIST_BOX(list_box), row);
}

static char *grid_icon_name(const char *icon) {
    if (!icon) return g_strdup("text-x-generic");
    const char *suffix = "-symbolic";
    size_t slen = strlen(suffix);
    size_t len = strlen(icon);
    if (len > slen && strcmp(icon + len - slen, suffix) == 0) {
        char *base = g_strndup(icon, len - slen);
        GtkIconTheme *theme =
            gtk_icon_theme_get_for_display(gdk_display_get_default());
        if (theme && gtk_icon_theme_has_icon(theme, base)) return base;
        g_free(base);
    }
    return g_strdup(icon);
}

static void add_grid_card(const char *icon, const char *name,
                          const char *size_text, const char *mtime_text) {
    GtkWidget *child = gtk_flow_box_child_new();
    GtkWidget *card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_widget_add_css_class(card, "grid-card");
    gtk_widget_set_hexpand(card, TRUE);
    gtk_widget_set_valign(child, GTK_ALIGN_START);
    gtk_widget_set_vexpand(child, FALSE);

    char *icon_name = grid_icon_name(icon);
    GtkWidget *img = gtk_image_new_from_icon_name(icon_name);
    g_free(icon_name);
    gtk_image_set_pixel_size(GTK_IMAGE(img), 52);
    gtk_widget_set_halign(img, GTK_ALIGN_CENTER);

    GtkWidget *name_label = gtk_label_new(name);
    gtk_label_set_xalign(GTK_LABEL(name_label), 0.5f);
    gtk_label_set_ellipsize(GTK_LABEL(name_label), PANGO_ELLIPSIZE_MIDDLE);
    gtk_label_set_max_width_chars(GTK_LABEL(name_label), 10);
    gtk_widget_set_hexpand(name_label, TRUE);
    gtk_widget_add_css_class(name_label, "grid-name");

    char *tip = g_strdup_printf("%s\n%s  •  %s", name, size_text, mtime_text);
    gtk_widget_set_tooltip_text(child, tip);
    g_free(tip);

    gtk_box_append(GTK_BOX(card), img);
    gtk_box_append(GTK_BOX(card), name_label);
    gtk_flow_box_child_set_child(GTK_FLOW_BOX_CHILD(child), card);
    attach_row_drag_source(child);
    gtk_flow_box_append(GTK_FLOW_BOX(flow_box), child);
}

void ui_add_row(const char *icon, const char *name, const char *size_text,
                const char *mtime_text) {
    if (!list_box || !flow_box) return;
    if (grid_mode)
        add_grid_card(icon, name, size_text, mtime_text);
    else
        add_list_row(icon, name, size_text, mtime_text);
}

static void on_path_activate(GtkEntry *entry, gpointer data) {
    (void)data;
    zig_navigate_requested(gtk_editable_get_text(GTK_EDITABLE(entry)));
}

static void on_search_changed(GtkSearchEntry *entry, gpointer data) {
    (void)data;
    zig_filter_changed(gtk_editable_get_text(GTK_EDITABLE(entry)));
}

static void on_hidden_toggled(GtkToggleButton *btn, gpointer data) {
    (void)data;
    zig_hidden_toggled(gtk_toggle_button_get_active(btn) ? 1 : 0);
}

static void on_back_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_back();
}
static void on_forward_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_forward();
}
static void on_up_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_up();
}
static void on_home_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_home();
}
static void on_refresh_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_refresh();
}
static void on_new_folder_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_new_folder();
}
static void on_new_file_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_new_file();
}
static void on_rename_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_rename();
}
static void on_copy_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_copy();
}
static void on_cut_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_cut();
}
static void on_paste_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_paste();
}
static void on_trash_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_trash();
}
static void on_terminal_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    zig_terminal();
}

static void on_place_activated(GtkListBox *box, GtkListBoxRow *row, gpointer data) {
    (void)box;
    (void)data;
    if (!row) return;
    zig_place_clicked(gtk_list_box_row_get_index(row));
}

static void on_row_activated(GtkListBox *box, GtkListBoxRow *row, gpointer data) {
    (void)box;
    (void)data;
    if (!row) return;
    zig_row_activated(gtk_list_box_row_get_index(row));
}

static void on_row_selected(GtkListBox *box, GtkListBoxRow *row, gpointer data) {
    (void)box;
    (void)data;
    if (row) zig_selection_changed(gtk_list_box_row_get_index(row));
    else zig_selection_changed(-1);
}

static void on_flow_child_activated(GtkFlowBox *box, GtkFlowBoxChild *child,
                                    gpointer data) {
    (void)box;
    (void)data;
    if (!child) return;
    zig_row_activated(gtk_flow_box_child_get_index(child));
}

static void on_flow_selected_changed(GtkFlowBox *box, gpointer data) {
    (void)data;
    GList *sel = gtk_flow_box_get_selected_children(box);
    if (sel) {
        zig_selection_changed(
            gtk_flow_box_child_get_index(GTK_FLOW_BOX_CHILD(sel->data)));
        g_list_free(sel);
    } else {
        zig_selection_changed(-1);
    }
}

static void on_view_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    (void)data;
    ui_toggle_view();
}

enum {
    CTX_OPEN = 1,
    CTX_PLAY,
    CTX_COPY,
    CTX_CUT,
    CTX_PASTE,
    CTX_EXTRACT,
    CTX_EXTRACT_HERE,
    CTX_RENAME,
    CTX_TRASH,
    CTX_NEW_FOLDER,
    CTX_NEW_FILE,
    CTX_REFRESH,
    CTX_TERMINAL,
    CTX_VIEW,
    CTX_PROPERTIES
};

static void close_context_popover(void) {
    if (!context_popover) return;
    GtkWidget *pop = context_popover;
    context_popover = NULL;
    gtk_widget_unparent(pop);
}

static void on_context_popover_closed(GtkPopover *pop, gpointer data) {
    (void)data;
    if (context_popover == GTK_WIDGET(pop)) context_popover = NULL;
    gtk_widget_unparent(GTK_WIDGET(pop));
}

static void on_context_item_clicked(GtkButton *btn, gpointer data) {
    (void)data;
    int action = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(btn), "ryufimanager-action"));
    if (context_popover) gtk_popover_popdown(GTK_POPOVER(context_popover));
    switch (action) {
        case CTX_OPEN: zig_activate_selected(); break;
        case CTX_PLAY: zig_play_selected(); break;
        case CTX_COPY: zig_copy(); break;
        case CTX_CUT: zig_cut(); break;
        case CTX_PASTE: zig_paste(); break;
        case CTX_EXTRACT: zig_extract_selected(); break;
        case CTX_EXTRACT_HERE: zig_extract_here(); break;
        case CTX_RENAME: zig_rename(); break;
        case CTX_TRASH: zig_trash(); break;
        case CTX_NEW_FOLDER: zig_new_folder(); break;
        case CTX_NEW_FILE: zig_new_file(); break;
        case CTX_REFRESH: zig_refresh(); break;
        case CTX_TERMINAL: zig_terminal(); break;
        case CTX_VIEW: ui_toggle_view(); break;
        case CTX_PROPERTIES: zig_show_properties(); break;
        default: break;
    }
}

static void add_context_item(GtkWidget *box, const char *label, int action,
                             gboolean sensitive) {
    GtkWidget *btn = gtk_button_new_with_label(label);
    gtk_widget_set_sensitive(btn, sensitive);
    gtk_widget_set_hexpand(btn, TRUE);
    GtkWidget *child = gtk_button_get_child(GTK_BUTTON(btn));
    if (child && GTK_IS_LABEL(child))
        gtk_label_set_xalign(GTK_LABEL(child), 0.0f);
    g_object_set_data(G_OBJECT(btn), "ryufimanager-action", GINT_TO_POINTER(action));
    g_signal_connect(btn, "clicked", G_CALLBACK(on_context_item_clicked), NULL);
    gtk_box_append(GTK_BOX(box), btn);
}

static void add_context_sep(GtkWidget *box) {
    gtk_box_append(GTK_BOX(box),
                   gtk_separator_new(GTK_ORIENTATION_HORIZONTAL));
}

static void show_context_menu(GtkWidget *view, double x, double y,
                              gboolean has_row) {
    close_context_popover();

    GtkWidget *pop = gtk_popover_new();
    gtk_popover_set_has_arrow(GTK_POPOVER(pop), FALSE);
    g_signal_connect(pop, "closed",
                     G_CALLBACK(on_context_popover_closed), NULL);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gboolean has_clip = zig_has_clip() != 0;

    if (has_row) {
        add_context_item(box, "Buka", CTX_OPEN, TRUE);
        if (zig_selected_can_play() != 0) {
            add_context_item(box, "Putar di mpv", CTX_PLAY, TRUE);
        }
        if (zig_selected_can_extract() != 0) {
            add_context_item(box, "Ekstrak ke folder", CTX_EXTRACT, TRUE);
            add_context_item(box, "Ekstrak di sini", CTX_EXTRACT_HERE, TRUE);
        }
        add_context_sep(box);
        add_context_item(box, "Copy", CTX_COPY, TRUE);
        add_context_item(box, "Cut", CTX_CUT, TRUE);
        add_context_item(box, "Paste", CTX_PASTE, has_clip);
        add_context_sep(box);
        add_context_item(box, "Rename", CTX_RENAME, TRUE);
        add_context_item(box, "Buang ke Trash", CTX_TRASH, TRUE);
        add_context_item(box, "Properties", CTX_PROPERTIES, TRUE);
    } else {
        add_context_item(box, "Folder Baru", CTX_NEW_FOLDER, TRUE);
        add_context_item(box, "File Baru", CTX_NEW_FILE, TRUE);
        add_context_item(box, "Paste", CTX_PASTE, has_clip);
        add_context_sep(box);
        add_context_item(box, "Refresh", CTX_REFRESH, TRUE);
        add_context_item(box, "Buka Terminal", CTX_TERMINAL, TRUE);
    }
    add_context_sep(box);
    add_context_item(box, grid_mode ? "Tampilan List" : "Tampilan Grid",
                     CTX_VIEW, TRUE);

    gtk_popover_set_child(GTK_POPOVER(pop), box);
    GtkWidget *parent = window ? window : view;
    gtk_widget_set_parent(pop, parent);
    graphene_point_t in_pt = GRAPHENE_POINT_INIT((float)x, (float)y);
    graphene_point_t out_pt = in_pt;
    if (parent != view) {
        gboolean ok = gtk_widget_compute_point(view, parent, &in_pt, &out_pt);
        (void)ok;
    }
    GdkRectangle rect = { (int)out_pt.x, (int)out_pt.y, 1, 1 };
    gtk_popover_set_pointing_to(GTK_POPOVER(pop), &rect);
    context_popover = pop;
    gtk_popover_popup(GTK_POPOVER(pop));
}

static void on_list_right_click(GtkGestureClick *gesture, int n_press,
                                double x, double y, gpointer data) {
    (void)n_press;
    (void)data;
    GtkWidget *view = gtk_event_controller_get_widget(GTK_EVENT_CONTROLLER(gesture));
    if (!view) return;
    gtk_gesture_set_state(GTK_GESTURE(gesture), GTK_EVENT_SEQUENCE_CLAIMED);
    if (GTK_IS_FLOW_BOX(view)) {
        GtkFlowBoxChild *child = flow_child_at(view, x, y);
        if (child) {
            gtk_flow_box_select_child(GTK_FLOW_BOX(view), child);
            show_context_menu(view, x, y, TRUE);
        } else {
            gtk_flow_box_unselect_all(GTK_FLOW_BOX(view));
            show_context_menu(view, x, y, FALSE);
        }
        return;
    }
    GtkListBoxRow *row = gtk_list_box_get_row_at_y(GTK_LIST_BOX(view), (int)y);
    if (row) {
        gtk_list_box_select_row(GTK_LIST_BOX(view), row);
        show_context_menu(view, x, y, TRUE);
    } else {
        gtk_list_box_unselect_all(GTK_LIST_BOX(view));
        show_context_menu(view, x, y, FALSE);
    }
}

static gboolean on_capture_key_pressed(GtkEventControllerKey *controller,
                                       guint keyval, guint keycode,
                                       GdkModifierType state, gpointer data) {
    (void)controller;
    (void)keycode;
    (void)data;
    if (prompt_window || props_window) return FALSE;
    GdkModifierType mods = state & gtk_accelerator_get_default_mod_mask();
    if ((mods & GDK_ALT_MASK) == 0 || (mods & GDK_CONTROL_MASK) != 0) return FALSE;
    if (keyval != GDK_KEY_Return && keyval != GDK_KEY_KP_Enter) return FALSE;
    GtkWidget *focus = gtk_root_get_focus(GTK_ROOT(window));
    if (focus == path_entry || focus == search_entry) return FALSE;
    zig_show_properties();
    return TRUE;
}

static gboolean on_key_pressed(GtkEventControllerKey *controller, guint keyval,
                               guint keycode, GdkModifierType state,
                               gpointer data) {
    (void)controller;
    (void)keycode;
    (void)data;
    if (prompt_window) return FALSE;

    GtkWidget *focus = gtk_root_get_focus(GTK_ROOT(window));
    GdkModifierType mods = state & gtk_accelerator_get_default_mod_mask();
    gboolean ctrl = (mods & GDK_CONTROL_MASK) != 0;
    gboolean shift = (mods & GDK_SHIFT_MASK) != 0;
    gboolean alt = (mods & GDK_ALT_MASK) != 0;
    guint lower = gdk_keyval_to_lower(keyval);

    if (focus == path_entry) {
        if (keyval == GDK_KEY_Escape && mods == 0) {
            zig_cancel_path_edit();
            return TRUE;
        }
        if (ctrl && !alt && lower == GDK_KEY_l) {
            gtk_editable_select_region(GTK_EDITABLE(path_entry), 0, -1);
            return TRUE;
        }
        return FALSE;
    }
    if (focus == search_entry) {
        if (keyval == GDK_KEY_Escape && mods == 0) {
            if (strlen(gtk_editable_get_text(GTK_EDITABLE(search_entry))) > 0) {
                gtk_editable_set_text(GTK_EDITABLE(search_entry), "");
                return TRUE;
            }
            ui_focus_list();
            return TRUE;
        }
        if (ctrl && !alt && lower == GDK_KEY_l) {
            ui_focus_path_entry();
            return TRUE;
        }
        return FALSE;
    }

    if (ctrl && !alt) {
        if (!shift && lower == GDK_KEY_l) { ui_focus_path_entry(); return TRUE; }
        if (!shift && lower == GDK_KEY_h) { ui_toggle_hidden(); return TRUE; }
        if (!shift && lower == GDK_KEY_g) { ui_toggle_view(); return TRUE; }
        if (!shift && lower == GDK_KEY_r) { zig_refresh(); return TRUE; }
        if (!shift && lower == GDK_KEY_c) { zig_copy(); return TRUE; }
        if (!shift && lower == GDK_KEY_x) { zig_cut(); return TRUE; }
        if (!shift && lower == GDK_KEY_v) { zig_paste(); return TRUE; }
        if (shift && lower == GDK_KEY_n) { zig_new_folder(); return TRUE; }
        if (!shift && lower == GDK_KEY_n) { zig_new_file(); return TRUE; }
        return FALSE;
    }

    if (alt && !ctrl) {
        if (keyval == GDK_KEY_Left) { zig_back(); return TRUE; }
        if (keyval == GDK_KEY_Right) { zig_forward(); return TRUE; }
        if (keyval == GDK_KEY_Up) { zig_up(); return TRUE; }
        if (keyval == GDK_KEY_Return || keyval == GDK_KEY_KP_Enter) {
            zig_show_properties();
            return TRUE;
        }
        return FALSE;
    }

    if (mods == 0) {
        if (keyval == GDK_KEY_F2) { zig_rename(); return TRUE; }
        if (keyval == GDK_KEY_Delete) { zig_trash(); return TRUE; }
        if (keyval == GDK_KEY_BackSpace) { zig_up(); return TRUE; }
        if (keyval == GDK_KEY_Return || keyval == GDK_KEY_KP_Enter) {
            if (focus && (GTK_IS_BUTTON(focus) || focus == active_view()))
                return FALSE;
            zig_activate_selected();
            return TRUE;
        }
        if (keyval == GDK_KEY_Escape) {
            ui_focus_list();
            return TRUE;
        }
    }
    return FALSE;
}

static void attach_view_controllers(GtkWidget *view) {
    GtkGesture *right_click = gtk_gesture_click_new();
    gtk_gesture_single_set_button(GTK_GESTURE_SINGLE(right_click),
                                  GDK_BUTTON_SECONDARY);
    g_signal_connect(right_click, "pressed",
                     G_CALLBACK(on_list_right_click), NULL);
    gtk_widget_add_controller(view, GTK_EVENT_CONTROLLER(right_click));

    GtkDropTarget *drop = gtk_drop_target_new(
        GDK_TYPE_FILE_LIST, GDK_ACTION_COPY | GDK_ACTION_MOVE);
    g_signal_connect(drop, "drop", G_CALLBACK(on_list_drop), NULL);
    gtk_widget_add_controller(view, GTK_EVENT_CONTROLLER(drop));
}

static void on_activate(GtkApplication *application, gpointer user_data) {
    (void)user_data;

    GdkDisplay *display = gdk_display_get_default();
    GtkCssProvider *provider = gtk_css_provider_new();
    gtk_css_provider_load_from_string(provider, css);
    gtk_style_context_add_provider_for_display(
        display, GTK_STYLE_PROVIDER(provider),
        GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    g_object_unref(provider);

    window = gtk_application_window_new(application);
    gtk_window_set_title(GTK_WINDOW(window), "ryufimanager");
    gtk_window_set_default_size(GTK_WINDOW(window), 1100, 700);

    GtkWidget *header = gtk_header_bar_new();
    btn_back = make_icon_button("go-previous-symbolic", "Kembali (Alt+Left)",
                                G_CALLBACK(on_back_clicked));
    btn_forward = make_icon_button("go-next-symbolic", "Maju (Alt+Right)",
                                   G_CALLBACK(on_forward_clicked));
    btn_up = make_icon_button("go-up-symbolic", "Folder atas (Backspace)",
                              G_CALLBACK(on_up_clicked));
    GtkWidget *home_btn = make_icon_button("go-home-symbolic", "Home",
                                           G_CALLBACK(on_home_clicked));
    gtk_header_bar_pack_start(GTK_HEADER_BAR(header), btn_back);
    gtk_header_bar_pack_start(GTK_HEADER_BAR(header), btn_forward);
    gtk_header_bar_pack_start(GTK_HEADER_BAR(header), btn_up);
    gtk_header_bar_pack_start(GTK_HEADER_BAR(header), home_btn);

    path_entry = gtk_entry_new();
    gtk_widget_set_hexpand(path_entry, TRUE);
    gtk_widget_set_size_request(path_entry, 240, -1);
    gtk_widget_set_tooltip_text(path_entry, "Path (Ctrl+L)");
    g_signal_connect(path_entry, "activate", G_CALLBACK(on_path_activate), NULL);
    gtk_header_bar_set_title_widget(GTK_HEADER_BAR(header), path_entry);

    search_entry = gtk_search_entry_new();
    gtk_search_entry_set_placeholder_text(GTK_SEARCH_ENTRY(search_entry), "Cari...");
    gtk_search_entry_set_search_delay(GTK_SEARCH_ENTRY(search_entry), 0);
    gtk_widget_set_size_request(search_entry, 140, -1);
    g_signal_connect(search_entry, "changed",
                     G_CALLBACK(on_search_changed), NULL);
    gtk_header_bar_pack_end(GTK_HEADER_BAR(header), search_entry);

    hidden_btn = gtk_toggle_button_new();
    gtk_button_set_icon_name(GTK_BUTTON(hidden_btn), "view-reveal-symbolic");
    gtk_widget_set_tooltip_text(hidden_btn, "Tampilkan file tersembunyi (Ctrl+H)");
    g_signal_connect(hidden_btn, "toggled", G_CALLBACK(on_hidden_toggled), NULL);
    gtk_header_bar_pack_end(GTK_HEADER_BAR(header), hidden_btn);

    GtkWidget *refresh_btn = make_icon_button("view-refresh-symbolic",
                                              "Refresh (Ctrl+R)",
                                              G_CALLBACK(on_refresh_clicked));
    gtk_header_bar_pack_end(GTK_HEADER_BAR(header), refresh_btn);

    view_btn = make_icon_button("view-list-symbolic",
                                "Ganti ke tampilan list (Ctrl+G)",
                                G_CALLBACK(on_view_clicked));
    gtk_header_bar_pack_end(GTK_HEADER_BAR(header), view_btn);
    gtk_window_set_titlebar(GTK_WINDOW(window), header);

    GtkWidget *root = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_window_set_child(GTK_WINDOW(window), root);

    GtkWidget *paned = gtk_paned_new(GTK_ORIENTATION_HORIZONTAL);
    gtk_widget_set_vexpand(paned, TRUE);
    gtk_paned_set_position(GTK_PANED(paned), 190);
    gtk_paned_set_shrink_start_child(GTK_PANED(paned), FALSE);

    GtkWidget *side_scroll = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(side_scroll),
                                   GTK_POLICY_NEVER, GTK_POLICY_AUTOMATIC);
    gtk_widget_set_size_request(side_scroll, 180, -1);
    sidebar = gtk_list_box_new();
    gtk_widget_add_css_class(sidebar, "sidebar");
    gtk_list_box_set_selection_mode(GTK_LIST_BOX(sidebar), GTK_SELECTION_SINGLE);
    gtk_list_box_set_activate_on_single_click(GTK_LIST_BOX(sidebar), TRUE);
    g_signal_connect(sidebar, "row-activated",
                     G_CALLBACK(on_place_activated), NULL);
    GtkDropTarget *side_drop = gtk_drop_target_new(
        GDK_TYPE_FILE_LIST, GDK_ACTION_COPY | GDK_ACTION_MOVE);
    g_signal_connect(side_drop, "drop", G_CALLBACK(on_sidebar_drop), NULL);
    gtk_widget_add_controller(sidebar, GTK_EVENT_CONTROLLER(side_drop));
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(side_scroll), sidebar);
    gtk_paned_set_start_child(GTK_PANED(paned), side_scroll);

    GtkWidget *list_scroll = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(list_scroll),
                                   GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);
    view_stack = gtk_stack_new();
    gtk_widget_set_vexpand(view_stack, TRUE);
    gtk_widget_set_hexpand(view_stack, TRUE);

    list_box = gtk_list_box_new();
    gtk_widget_set_vexpand(list_box, TRUE);
    gtk_list_box_set_selection_mode(GTK_LIST_BOX(list_box), GTK_SELECTION_SINGLE);
    gtk_list_box_set_activate_on_single_click(GTK_LIST_BOX(list_box), FALSE);
    g_signal_connect(list_box, "row-activated",
                     G_CALLBACK(on_row_activated), NULL);
    g_signal_connect(list_box, "row-selected",
                     G_CALLBACK(on_row_selected), NULL);
    attach_view_controllers(list_box);

    flow_box = gtk_flow_box_new();
    gtk_widget_set_vexpand(flow_box, FALSE);
    gtk_widget_set_valign(flow_box, GTK_ALIGN_START);
    gtk_widget_set_hexpand(flow_box, TRUE);
    gtk_widget_add_css_class(flow_box, "file-grid");
    gtk_flow_box_set_selection_mode(GTK_FLOW_BOX(flow_box), GTK_SELECTION_SINGLE);
    gtk_flow_box_set_activate_on_single_click(GTK_FLOW_BOX(flow_box), FALSE);
    gtk_flow_box_set_homogeneous(GTK_FLOW_BOX(flow_box), TRUE);
    gtk_flow_box_set_min_children_per_line(GTK_FLOW_BOX(flow_box), 1);
    gtk_flow_box_set_max_children_per_line(GTK_FLOW_BOX(flow_box), 8);
    gtk_flow_box_set_row_spacing(GTK_FLOW_BOX(flow_box), 8);
    gtk_flow_box_set_column_spacing(GTK_FLOW_BOX(flow_box), 8);
    g_signal_connect(flow_box, "child-activated",
                     G_CALLBACK(on_flow_child_activated), NULL);
    g_signal_connect(flow_box, "selected-children-changed",
                     G_CALLBACK(on_flow_selected_changed), NULL);
    attach_view_controllers(flow_box);

    gtk_stack_add_named(GTK_STACK(view_stack), list_box, "list");
    gtk_stack_add_named(GTK_STACK(view_stack), flow_box, "grid");
    gtk_stack_set_visible_child_name(GTK_STACK(view_stack), "grid");
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(list_scroll), view_stack);
    gtk_paned_set_end_child(GTK_PANED(paned), list_scroll);
    gtk_box_append(GTK_BOX(root), paned);

    GtkWidget *bar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);
    gtk_widget_add_css_class(bar, "actionbar");
    gtk_box_append(GTK_BOX(bar), make_text_button("Folder+", "Folder baru (Ctrl+Shift+N)",
                                                  G_CALLBACK(on_new_folder_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("File+", "File baru (Ctrl+N)",
                                                  G_CALLBACK(on_new_file_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Rename", "Ganti nama (F2)",
                                                  G_CALLBACK(on_rename_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Copy", "Salin (Ctrl+C)",
                                                  G_CALLBACK(on_copy_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Cut", "Pindah (Ctrl+X)",
                                                  G_CALLBACK(on_cut_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Paste", "Tempel (Ctrl+V)",
                                                  G_CALLBACK(on_paste_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Trash", "Buang ke trash (Delete)",
                                                  G_CALLBACK(on_trash_clicked)));
    gtk_box_append(GTK_BOX(bar), make_text_button("Terminal", "Buka terminal di folder ini",
                                                  G_CALLBACK(on_terminal_clicked)));

    status_label = gtk_label_new("");
    gtk_label_set_xalign(GTK_LABEL(status_label), 1.0f);
    gtk_label_set_ellipsize(GTK_LABEL(status_label), PANGO_ELLIPSIZE_START);
    gtk_widget_set_hexpand(status_label, TRUE);
    gtk_widget_add_css_class(status_label, "status");
    gtk_box_append(GTK_BOX(bar), status_label);

    total_label = gtk_label_new("");
    gtk_label_set_xalign(GTK_LABEL(total_label), 1.0f);
    gtk_widget_add_css_class(total_label, "status");
    gtk_widget_set_margin_start(total_label, 12);
    gtk_box_append(GTK_BOX(bar), total_label);
    gtk_box_append(GTK_BOX(root), bar);

    GtkEventController *kc = gtk_event_controller_key_new();
    g_signal_connect(kc, "key-pressed", G_CALLBACK(on_key_pressed), NULL);
    gtk_widget_add_controller(window, kc);

    GtkEventController *cap = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(cap, GTK_PHASE_CAPTURE);
    g_signal_connect(cap, "key-pressed",
                     G_CALLBACK(on_capture_key_pressed), NULL);
    gtk_widget_add_controller(window, cap);

    gtk_window_present(GTK_WINDOW(window));
    zig_start();
}

static int dir_has_entries(const char *path) {
    DIR *d = opendir(path);
    if (!d) return 0;
    int found = 0;
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0) {
            found = 1;
            break;
        }
    }
    closedir(d);
    return found;
}

static void configure_vulkan_renderer(void) {
    if (getenv("GSK_RENDERER") != NULL) return;
    int ok = dir_has_entries("/usr/share/vulkan/icd.d") ||
             dir_has_entries("/etc/vulkan/icd.d");
    const char *home = getenv("HOME");
    if (!ok && home && *home) {
        char user_icd[PATH_MAX];
        snprintf(user_icd, sizeof(user_icd), "%s/.local/share/vulkan/icd.d", home);
        ok = dir_has_entries(user_icd);
    }
    if (ok) setenv("GSK_RENDERER", "vulkan", 1);
}

int ui_run(void) {
    configure_vulkan_renderer();
    app = gtk_application_new("id.topi.Ryufimanager", G_APPLICATION_DEFAULT_FLAGS);
    if (!app) return 1;
    g_signal_connect(app, "activate", G_CALLBACK(on_activate), NULL);
    int status = g_application_run(G_APPLICATION(app), 0, NULL);
    g_object_unref(app);
    app = NULL;
    return status;
}
