const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const cflags_raw = b.run(&.{ "pkg-config", "--cflags-only-I", "gtk4" });
    const tc = b.addTranslateC(.{
        .root_source_file = b.path("src/c.h"),
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });
    var cflags = std.mem.tokenizeAny(u8, cflags_raw, " \t\r\n");
    while (cflags.next()) |flag| {
        if (std.mem.startsWith(u8, flag, "-I")) tc.addIncludePath(.{ .cwd_relative = flag[2..] });
    }
    const c_mod = tc.createModule();

    const app_mod = b.createModule(.{
        .root_source_file = b.path("src/main.zig"),
        .target = target,
        .optimize = optimize,
        .imports = &.{.{ .name = "c", .module = c_mod }},
    });
    app_mod.linkSystemLibrary("gtk4", .{});
    app_mod.link_libc = true;
    app_mod.addIncludePath(b.path("src"));
    app_mod.addCSourceFile(.{ .file = b.path("src/shim.c"), .flags = &.{ "-std=gnu11", "-O2" } });

    const exe = b.addExecutable(.{ .name = "ryumart", .root_module = app_mod });
    b.installArtifact(exe);

    const ask_mod = b.createModule(.{
        .root_source_file = b.path("src/askpass.zig"),
        .target = target,
        .optimize = optimize,
        .imports = &.{.{ .name = "c", .module = c_mod }},
    });
    ask_mod.linkSystemLibrary("gtk4", .{});
    ask_mod.link_libc = true;
    const ask = b.addExecutable(.{ .name = "ryumart-askpass", .root_module = ask_mod });
    b.installArtifact(ask);

    b.installFile("assets/id.topi.RyuMart.desktop", "share/applications/id.topi.RyuMart.desktop");
    b.installFile("assets/ryumart.svg", "share/icons/hicolor/scalable/apps/ryumart.svg");
    b.installFile("assets/ryumart-256.png", "share/icons/hicolor/256x256/apps/ryumart.png");
    b.installFile("assets/ryumart.svg", "share/ryumart/ryumart.svg");

    const run_step = b.step("run", "Run ryumart");
    const run_cmd = b.addRunArtifact(exe);
    run_step.dependOn(&run_cmd.step);

    const unit_tests = b.addTest(.{ .root_module = app_mod });
    const run_tests = b.addRunArtifact(unit_tests);
    const test_step = b.step("test", "Run unit tests");
    test_step.dependOn(&run_tests.step);

    const check = b.step("check", "Compile check");
    check.dependOn(&exe.step);
    check.dependOn(&ask.step);
}
