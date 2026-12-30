#ifndef RYUMART_C_H
#define RYUMART_C_H

#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <poll.h>
#include <pthread.h>

#include <gtk/gtk.h>
#include <glib.h>
#include <gdk/gdk.h>

typedef void (*ryumart_done_cb)(int exit_code, const char *out, size_t len, void *userdata);
typedef void (*ryumart_chunk_cb)(const char *chunk, size_t len, void *userdata);
void ryumart_exec_async(char *const *argv, int timeout_sec, ryumart_done_cb cb, void *userdata);
void ryumart_exec_async_stream(char *const *argv, int timeout_sec, ryumart_done_cb cb, ryumart_chunk_cb chunk_cb, void *userdata);
void ryumart_spawn_detached(char *const *argv);
int ryumart_pacman_lock_state(void);

#endif
