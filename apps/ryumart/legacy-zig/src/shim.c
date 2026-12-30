#define _GNU_SOURCE
#include "c.h"
#include <dirent.h>

typedef struct {
    char **argv;
    int timeout_sec;
    ryumart_done_cb cb;
    ryumart_chunk_cb chunk_cb;
    void *ud;
} ExecJob;

typedef struct {
    ryumart_chunk_cb cb;
    void *ud;
    char *buf;
    size_t len;
} ChunkMsg;

static gboolean deliver_chunk(gpointer data) {
    ChunkMsg *m = data;
    if (m->cb) m->cb(m->buf, m->len, m->ud);
    free(m->buf);
    free(m);
    return G_SOURCE_REMOVE;
}

typedef struct {
    ryumart_done_cb cb;
    void *ud;
    int code;
    char *out;
    size_t len;
} ExecResult;

static gboolean deliver_result(gpointer data) {
    ExecResult *r = data;
    if (r->cb) r->cb(r->code, r->out ? r->out : "", r->len, r->ud);
    free(r->out);
    free(r);
    return G_SOURCE_REMOVE;
}

static void *exec_thread(gpointer data) {
    ExecJob *job = data;
    int pfd[2];
    if (pipe(pfd) != 0) {
        ExecResult *r = calloc(1, sizeof(*r));
        r->cb = job->cb; r->ud = job->ud; r->code = 127; r->out = strdup(""); r->len = 0;
        g_idle_add(deliver_result, r);
        goto done;
    }
    pid_t pid = fork();
    if (pid == 0) {
        close(pfd[0]);
        dup2(pfd[1], STDOUT_FILENO);
        dup2(pfd[1], STDERR_FILENO);
        close(pfd[1]);
        int devnull = open("/dev/null", O_RDONLY);
        if (devnull >= 0) { dup2(devnull, STDIN_FILENO); close(devnull); }
        setenv("LC_ALL", "C", 1);
        setenv("LANG", "C", 1);
        execvp(job->argv[0], job->argv);
        _exit(127);
    }
    close(pfd[1]);
    if (pid < 0) {
        close(pfd[0]);
        ExecResult *r = calloc(1, sizeof(*r));
        r->cb = job->cb; r->ud = job->ud; r->code = 127; r->out = strdup(""); r->len = 0;
        g_idle_add(deliver_result, r);
        goto done;
    }
    size_t cap = 4096, len = 0;
    char *buf = malloc(cap);
    gint64 start = g_get_monotonic_time();
    gboolean timed_out = FALSE;
    gboolean eof = FALSE;
    int status = 0;
    gboolean reaped = FALSE;
    while (!eof || !reaped) {
        if (!eof) {
            struct pollfd p = { .fd = pfd[0], .events = POLLIN, .revents = 0 };
            int pr = poll(&p, 1, 100);
            if (pr > 0 && (p.revents & (POLLIN | POLLHUP | POLLERR))) {
                if (len + 4096 + 1 > cap) {
                    cap *= 2;
                    buf = realloc(buf, cap);
                }
                ssize_t n = read(pfd[0], buf + len, cap - len - 1);
                if (n > 0) {
                    if (job->chunk_cb) {
                        ChunkMsg *m = malloc(sizeof(*m));
                        if (m) {
                            m->cb = job->chunk_cb;
                            m->ud = job->ud;
                            m->len = (size_t)n;
                            m->buf = malloc((size_t)n + 1);
                            if (m->buf) {
                                memcpy(m->buf, buf + len, (size_t)n);
                                m->buf[n] = 0;
                                g_idle_add(deliver_chunk, m);
                            } else {
                                free(m);
                            }
                        }
                    }
                    len += (size_t)n;
                }
                else if (n == 0) { eof = TRUE; close(pfd[0]); }
            } else if (pr == 0 && reaped) {
                /* Child sudah selesai dan tidak ada data siap dibaca; jangan menunggu fd yang dipegang proses lain. */
                eof = TRUE;
                close(pfd[0]);
            }
        } else {
            g_usleep(20000);
        }
        if (!reaped) {
            pid_t w = waitpid(pid, &status, WNOHANG);
            if (w == pid) reaped = TRUE;
            else if (w < 0) { reaped = TRUE; status = 1 << 8; }
        }
        if (!reaped && job->timeout_sec > 0 && !timed_out &&
            (g_get_monotonic_time() - start) > (gint64)job->timeout_sec * 1000000LL) {
            timed_out = TRUE;
            kill(pid, SIGTERM);
            g_usleep(250000);
            if (waitpid(pid, &status, WNOHANG) == pid) reaped = TRUE;
            else kill(pid, SIGKILL);
        }
    }
    buf[len] = 0;
    int code = WIFEXITED(status) ? WEXITSTATUS(status) : (WIFSIGNALED(status) ? 128 + WTERMSIG(status) : 1);
    if (timed_out && code == 0) code = 124;
    ExecResult *r = calloc(1, sizeof(*r));
    r->cb = job->cb; r->ud = job->ud; r->code = code; r->out = buf; r->len = len;
    g_idle_add(deliver_result, r);
done:
    if (job) {
        for (size_t i = 0; job->argv && job->argv[i]; i++) free(job->argv[i]);
        free(job->argv);
        free(job);
    }
    return NULL;
}

void ryumart_exec_async_stream(char *const *argv, int timeout_sec, ryumart_done_cb cb, ryumart_chunk_cb chunk_cb, void *userdata) {
    ExecJob *job = calloc(1, sizeof(*job));
    if (!job) return;
    size_t n = 0;
    while (argv && argv[n]) n++;
    job->argv = calloc(n + 1, sizeof(char *));
    for (size_t i = 0; i < n; i++) job->argv[i] = strdup(argv[i]);
    job->argv[n] = NULL;
    job->timeout_sec = timeout_sec;
    job->cb = cb;
    job->chunk_cb = chunk_cb;
    job->ud = userdata;
    GThread *t = g_thread_new("ryumart-exec", exec_thread, job);
    g_thread_unref(t);
}

void ryumart_exec_async(char *const *argv, int timeout_sec, ryumart_done_cb cb, void *userdata) {
    ryumart_exec_async_stream(argv, timeout_sec, cb, NULL, userdata);
}

void ryumart_spawn_detached(char *const *argv) {
    g_spawn_async(NULL, (gchar **)argv, NULL,
        G_SPAWN_SEARCH_PATH | G_SPAWN_STDOUT_TO_DEV_NULL | G_SPAWN_STDERR_TO_DEV_NULL,
        NULL, NULL, NULL, NULL);
}

/* 0 = tidak ada lock, 1 = lock basi (tidak ada paket manager aktif), 2 = ada pacman/paru aktif */
int ryumart_pacman_lock_state(void) {
    if (access("/var/lib/pacman/db.lck", F_OK) != 0) return 0;
    DIR *d = opendir("/proc");
    if (!d) return 1;
    static const char *const names[] = { "pacman", "paru", "yay", "pikaur", "makepkg", NULL };
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (e->d_name[0] < '0' || e->d_name[0] > '9') continue;
        char path[64];
        snprintf(path, sizeof(path), "/proc/%s/comm", e->d_name);
        FILE *f = fopen(path, "r");
        if (!f) continue;
        char comm[64] = {0};
        if (fgets(comm, sizeof(comm), f)) {
            comm[strcspn(comm, "\n")] = 0;
            for (int i = 0; names[i]; i++) {
                if (strcmp(comm, names[i]) == 0) {
                    fclose(f);
                    closedir(d);
                    return 2;
                }
            }
        }
        fclose(f);
    }
    closedir(d);
    return 1;
}
