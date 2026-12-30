#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_uint, c_void};

#[repr(C)]
pub struct cairo_surface_t {
    _private: [u8; 0],
}
#[repr(C)]
pub struct cairo_t {
    _private: [u8; 0],
}
#[repr(C)]
pub struct cairo_pattern_t {
    _private: [u8; 0],
}

pub const CAIRO_FORMAT_ARGB32: c_int = 0;
pub const CAIRO_STATUS_SUCCESS: c_int = 0;
pub const CAIRO_OPERATOR_SOURCE: c_int = 1;
pub const CAIRO_OPERATOR_OVER: c_int = 2;
pub const CAIRO_FILTER_GOOD: c_int = 1;
pub const CAIRO_FILTER_NEAREST: c_int = 3;

#[link(name = "cairo")]
extern "C" {
    pub fn cairo_image_surface_create(format: c_int, width: c_int, height: c_int) -> *mut cairo_surface_t;
    pub fn cairo_image_surface_create_for_data(
        data: *mut u8,
        format: c_int,
        width: c_int,
        height: c_int,
        stride: c_int,
    ) -> *mut cairo_surface_t;
    pub fn cairo_image_surface_create_from_png(filename: *const c_char) -> *mut cairo_surface_t;
    pub fn cairo_surface_destroy(surface: *mut cairo_surface_t);
    pub fn cairo_surface_status(surface: *mut cairo_surface_t) -> c_int;
    pub fn cairo_image_surface_get_width(surface: *mut cairo_surface_t) -> c_int;
    pub fn cairo_image_surface_get_height(surface: *mut cairo_surface_t) -> c_int;
    pub fn cairo_image_surface_get_data(surface: *mut cairo_surface_t) -> *mut u8;
    pub fn cairo_image_surface_get_stride(surface: *mut cairo_surface_t) -> c_int;
    pub fn cairo_surface_mark_dirty(surface: *mut cairo_surface_t);
    pub fn cairo_surface_flush(surface: *mut cairo_surface_t);
    pub fn cairo_create(target: *mut cairo_surface_t) -> *mut cairo_t;
    pub fn cairo_destroy(cr: *mut cairo_t);
    pub fn cairo_save(cr: *mut cairo_t);
    pub fn cairo_restore(cr: *mut cairo_t);
    pub fn cairo_set_source_rgba(cr: *mut cairo_t, red: f64, green: f64, blue: f64, alpha: f64);
    pub fn cairo_set_source_surface(cr: *mut cairo_t, surface: *mut cairo_surface_t, x: f64, y: f64);
    pub fn cairo_get_source(cr: *mut cairo_t) -> *mut cairo_pattern_t;
    pub fn cairo_pattern_set_filter(pattern: *mut cairo_pattern_t, filter: c_int);
    pub fn cairo_new_sub_path(cr: *mut cairo_t);
    pub fn cairo_rectangle(cr: *mut cairo_t, x: f64, y: f64, width: f64, height: f64);
    pub fn cairo_arc(
        cr: *mut cairo_t,
        xc: f64,
        yc: f64,
        radius: f64,
        angle1: f64,
        angle2: f64,
    );
    pub fn cairo_close_path(cr: *mut cairo_t);
    pub fn cairo_fill(cr: *mut cairo_t);
    pub fn cairo_stroke(cr: *mut cairo_t);
    pub fn cairo_set_operator(cr: *mut cairo_t, op: c_int);
    pub fn cairo_paint(cr: *mut cairo_t);
    pub fn cairo_set_line_width(cr: *mut cairo_t, width: f64);
    pub fn cairo_clip(cr: *mut cairo_t);
    pub fn cairo_translate(cr: *mut cairo_t, tx: f64, ty: f64);
    pub fn cairo_scale(cr: *mut cairo_t, sx: f64, sy: f64);
    pub fn cairo_move_to(cr: *mut cairo_t, x: f64, y: f64);
}

#[repr(C)]
pub struct PangoFontDescription {
    _private: [u8; 0],
}
#[repr(C)]
pub struct PangoContext {
    _private: [u8; 0],
}
#[repr(C)]
pub struct PangoLayout {
    _private: [u8; 0],
}
#[repr(C)]
pub struct PangoAttrList {
    _private: [u8; 0],
}

#[repr(C)]
pub struct PangoAttribute {
    pub klass: *const c_void,
    pub start_index: u32,
    pub end_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PangoRectangle {
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
}

pub const PANGO_SCALE: c_int = 1024;
pub const PANGO_WEIGHT_MEDIUM: c_int = 500;
pub const PANGO_WEIGHT_SEMIBOLD: c_int = 600;
pub const PANGO_ELLIPSIZE_NONE: c_int = 0;
pub const PANGO_ELLIPSIZE_END: c_int = 3;

#[link(name = "pango-1.0")]
extern "C" {
    pub fn pango_font_description_from_string(desc: *const c_char) -> *mut PangoFontDescription;
    pub fn pango_font_description_copy(desc: *const PangoFontDescription) -> *mut PangoFontDescription;
    pub fn pango_font_description_free(desc: *mut PangoFontDescription);
    pub fn pango_font_description_set_size(desc: *mut PangoFontDescription, size: c_int);
    pub fn pango_font_description_set_absolute_size(desc: *mut PangoFontDescription, size: f64);
    pub fn pango_font_description_get_size(desc: *const PangoFontDescription) -> c_int;
    pub fn pango_font_description_get_size_is_absolute(desc: *const PangoFontDescription) -> c_int;
    pub fn pango_font_description_set_weight(desc: *mut PangoFontDescription, weight: c_int);
    pub fn pango_layout_new(context: *mut PangoContext) -> *mut PangoLayout;
    pub fn pango_layout_set_font_description(layout: *mut PangoLayout, desc: *mut PangoFontDescription);
    pub fn pango_layout_set_text(layout: *mut PangoLayout, text: *const c_char, length: c_int);
    pub fn pango_layout_set_single_paragraph_mode(layout: *mut PangoLayout, setting: c_int);
    pub fn pango_layout_get_pixel_extents(
        layout: *mut PangoLayout,
        ink: *mut PangoRectangle,
        logical: *mut PangoRectangle,
    );
    pub fn pango_layout_set_width(layout: *mut PangoLayout, width: c_int);
    pub fn pango_layout_set_ellipsize(layout: *mut PangoLayout, ellipsize: c_int);
    pub fn pango_layout_set_attributes(layout: *mut PangoLayout, attrs: *mut PangoAttrList);
    pub fn pango_attr_list_new() -> *mut PangoAttrList;
    pub fn pango_attr_list_unref(list: *mut PangoAttrList);
    pub fn pango_attr_list_insert(list: *mut PangoAttrList, attr: *mut PangoAttribute);
    pub fn pango_attr_weight_new(weight: c_int) -> *mut PangoAttribute;
    pub fn pango_attr_foreground_new(red: u16, green: u16, blue: u16) -> *mut PangoAttribute;
}

#[link(name = "pangocairo-1.0")]
extern "C" {
    pub fn pango_cairo_create_context(cr: *mut cairo_t) -> *mut PangoContext;
    pub fn pango_cairo_show_layout(cr: *mut cairo_t, layout: *mut PangoLayout);
}

#[repr(C)]
pub struct GError {
    _private: [u8; 0],
}
#[repr(C)]
pub struct RsvgHandle {
    _private: [u8; 0],
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RsvgRectangle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[link(name = "rsvg-2")]
extern "C" {
    pub fn rsvg_handle_new_from_file(
        filename: *const c_char,
        error: *mut *mut GError,
    ) -> *mut RsvgHandle;
    pub fn rsvg_handle_render_document(
        handle: *mut RsvgHandle,
        cr: *mut cairo_t,
        viewport: *const RsvgRectangle,
        error: *mut *mut GError,
    ) -> c_int;
}

#[link(name = "glib-2.0")]
extern "C" {
    pub fn g_error_free(error: *mut GError);
}

#[link(name = "gobject-2.0")]
extern "C" {
    pub fn g_object_unref(object: *mut c_void);
}

#[repr(C)]
pub struct GdkPixbuf {
    _private: [u8; 0],
}

#[link(name = "gdk_pixbuf-2.0")]
extern "C" {
    pub fn gdk_pixbuf_new_from_file_at_scale(
        filename: *const c_char,
        width: c_int,
        height: c_int,
        preserve_aspect_ratio: c_int,
        error: *mut *mut GError,
    ) -> *mut GdkPixbuf;
    pub fn gdk_pixbuf_get_width(pixbuf: *mut GdkPixbuf) -> c_int;
    pub fn gdk_pixbuf_get_height(pixbuf: *mut GdkPixbuf) -> c_int;
    pub fn gdk_pixbuf_get_n_channels(pixbuf: *mut GdkPixbuf) -> c_int;
    pub fn gdk_pixbuf_get_rowstride(pixbuf: *mut GdkPixbuf) -> c_int;
    pub fn gdk_pixbuf_get_pixels(pixbuf: *mut GdkPixbuf) -> *mut u8;
}

#[repr(C)]
pub struct xkb_context {
    _private: [u8; 0],
}
#[repr(C)]
pub struct xkb_keymap {
    _private: [u8; 0],
}
#[repr(C)]
pub struct xkb_state {
    _private: [u8; 0],
}

pub const XKB_CONTEXT_NO_FLAGS: c_int = 0;
pub const XKB_KEYMAP_FORMAT_TEXT_V1: c_int = 1;
pub const XKB_KEYMAP_COMPILE_NO_FLAGS: c_int = 0;
pub const XKB_STATE_MODS_EFFECTIVE: c_int = 1 << 3;

#[link(name = "xkbcommon")]
extern "C" {
    pub fn xkb_context_new(flags: c_int) -> *mut xkb_context;
    pub fn xkb_context_unref(context: *mut xkb_context);
    pub fn xkb_keymap_new_from_buffer(
        context: *mut xkb_context,
        buffer: *const c_char,
        length: usize,
        format: c_int,
        flags: c_int,
    ) -> *mut xkb_keymap;
    pub fn xkb_keymap_unref(keymap: *mut xkb_keymap);
    pub fn xkb_state_new(keymap: *mut xkb_keymap) -> *mut xkb_state;
    pub fn xkb_state_unref(state: *mut xkb_state);
    pub fn xkb_state_key_get_one_sym(state: *mut xkb_state, key: u32) -> u32;
    pub fn xkb_state_key_get_utf8(
        state: *mut xkb_state,
        key: u32,
        buffer: *mut c_char,
        size: usize,
    ) -> c_int;
    pub fn xkb_state_mod_name_is_active(
        state: *mut xkb_state,
        name: *const c_char,
        kind: c_int,
    ) -> c_int;
    pub fn xkb_state_update_mask(
        state: *mut xkb_state,
        depressed_mods: u32,
        latched_mods: u32,
        locked_mods: u32,
        depressed_layout: u32,
        latched_layout: u32,
        locked_layout: u32,
    ) -> c_uint;
}
