/*
 * External mode: runs the model and talks to RustLab while it runs.
 *
 * The program listens on one TCP port, on 127.0.0.1 unless told otherwise, and serves one
 * client at a time. Everything goes in frames: 4 bytes for the kind, 4 bytes for the length of
 * what follows, and that many bytes. Whole numbers have their low byte first; signals and
 * parameters are 8-byte floating-point numbers (IEEE 754), also with the low byte first.
 *
 * From the client:
 *   1 HELLO  nothing                          answered by INFO
 *   2 SET    number of the first parameter    answered by OK or ERROR; the new values count
 *            (4 bytes), then values           from the next step on
 *   3 START  nothing                          answered by OK; starts from the beginning
 *   4 STOP   nothing                          answered by OK, then END
 *   5 BYE    nothing                          ends the connection
 * To the client:
 *   1 INFO   version, signals, parameters, state (4 bytes each; state 0: waits, 1: runs),
 *            checksum of the model (8 bytes), start time, step, stop time (8 bytes each)
 *   2 OK     nothing
 *   3 DATA   rows: the time, then every signal
 *   4 END    text; empty if nothing went wrong
 *   9 ERROR  text
 *
 * A frame from the client may have at most RL_MOST bytes; a longer one ends the connection.
 * There is no password and no encryption: open the port to other machines only in a network
 * you trust.
 */
#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#define _DARWIN_C_SOURCE
#endif
#include "e1.h"
#include <errno.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#pragma comment(lib, "ws2_32.lib")
typedef SOCKET rl_socket;
#define RL_NONE INVALID_SOCKET
#define rl_close closesocket
static int rl_later(void) { return WSAGetLastError() == WSAEWOULDBLOCK; }
static void rl_free(rl_socket s) { u_long on = 1; ioctlsocket(s, FIONBIO, &on); }
static double rl_now(void) { return (double)GetTickCount64() * 1e-3; }
#else
#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <signal.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
typedef int rl_socket;
#define RL_NONE (-1)
#define rl_close close
static int rl_later(void) { return errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR; }
static void rl_free(rl_socket s) { fcntl(s, F_SETFL, fcntl(s, F_GETFL, 0) | O_NONBLOCK); }
static double rl_now(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + 1e-9 * (double)t.tv_nsec;
}
#endif

#define RL_SIGNALS 8
#define RL_PARAMS 8
#define RL_CHECKSUM UINT64_C(0x7ceaa5d10cc29491)
#define RL_MOST (4 + 8 * (RL_PARAMS + 1))
#define RL_ROW (8 * (RL_SIGNALS + 1))
/* Room for what waits to be sent. */
#define RL_ROOM (65536 + 64 * RL_ROW)

static double rl_param[RL_PARAMS + 1] = { 5.0, 1.0, 0.0, 1.0, 2.0, 0.0, 2.0, 1.0 };
static unsigned char rl_in[8 + RL_MOST], rl_out[RL_ROOM];
static size_t rl_got, rl_kept;
static rl_socket rl_client = RL_NONE;

/* Give the parameters to the model. */
static void rl_set(const double *p)
{
(void)p;
e1_P.c_Value = (real_T)p[0];
e1_P.s_Amplitude = (real_T)p[1];
e1_P.s_Bias = (real_T)p[2];
for (int_T i = 0; i < 2; i++) {
  e1_P.s_Frequency[i] = (real_T)p[i + 3];
}
e1_P.s_Phase = (real_T)p[5];
e1_P.g_Gain = (real_T)p[6];
e1_P.x_InitialCondition = (real_T)p[7];
}
static void rl_signals(double *y)
{
(void)y;
y[0] = e1_Y.y[0];
y[1] = e1_Y.y[1];
y[2] = e1_Y.z;
y[3] = e1_L.sc[0];
y[4] = e1_L.sc[1];
y[5] = e1_L.w[0];
y[6] = e1_L.w[1];
y[7] = e1_L.ds;
}

static void put32(unsigned char *p, uint32_t v)
{
    for (int k = 0; k < 4; k++) p[k] = (unsigned char)(v >> (8 * k));
}
static uint32_t get32(const unsigned char *p)
{
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}
static void put64(unsigned char *p, uint64_t v)
{
    put32(p, (uint32_t)v);
    put32(p + 4, (uint32_t)(v >> 32));
}
static void put_real(unsigned char *p, double v)
{
    uint64_t b;
    memcpy(&b, &v, 8);
    put64(p, b);
}
static double get_real(const unsigned char *p)
{
    double v;
    uint64_t b = get32(p) | (uint64_t)get32(p + 4) << 32;
    memcpy(&v, &b, 8);
    return v;
}
static void rl_drop(void)
{
    if (rl_client != RL_NONE) rl_close(rl_client);
    rl_client = RL_NONE;
    rl_got = rl_kept = 0;
}
/* Send what waits, as far as the connection takes it. */
static void rl_flush(void)
{
    while (rl_client != RL_NONE && rl_kept > 0) {
        int n = (int)send(rl_client, (const char *)rl_out, rl_kept, 0);
        if (n > 0) {
            rl_kept -= (size_t)n;
            memmove(rl_out, rl_out + n, rl_kept);
        } else if (n < 0 && rl_later()) {
            return;
        } else {
            rl_drop();
        }
    }
}
/* Begin a frame of n bytes; gives the place for them, or NULL if there is no room. */
static unsigned char *rl_frame(uint32_t kind, size_t n)
{
    unsigned char *p = rl_out + rl_kept;
    if (rl_client == RL_NONE) return NULL;
    if (rl_kept + 8 + n > sizeof rl_out) return NULL;
    put32(p, kind);
    put32(p + 4, (uint32_t)n);
    rl_kept += 8 + n;
    return p + 8;
}
static void rl_text(uint32_t kind, const char *s)
{
    size_t n = strlen(s);
    unsigned char *p;
    if (n > 1000) n = 1000;
    p = rl_frame(kind, n);
    if (p != NULL) memcpy(p, s, n);
}
/* Wait until something can be read from s, or from the client, at most `wait` seconds. */
static void rl_wait(rl_socket s, double wait)
{
    fd_set r, w;
    struct timeval t;
    rl_socket most = s;
    FD_ZERO(&r);
    FD_ZERO(&w);
    FD_SET(s, &r);
    if (rl_client != RL_NONE) {
        FD_SET(rl_client, &r);
        if (rl_kept > 0) FD_SET(rl_client, &w);
        if (rl_client > most) most = rl_client;
    }
    if (wait < 0.0) wait = 0.0;
    t.tv_sec = (long)wait;
    t.tv_usec = (int)((wait - (double)t.tv_sec) * 1e6);
    select((int)most + 1, &r, &w, NULL, &t);
}
/* Look for a client and for what it sent. `run` is 1 while the model runs; gives 1 to start,
   2 to stop, 3 if the client has gone. */
static int rl_serve(rl_socket s, int run, double stop)
{
    int asked = 0, n;
    rl_socket c = accept(s, NULL, NULL);
    if (c != RL_NONE) {
#ifndef _WIN32
        if (c >= FD_SETSIZE) {
            rl_close(c);
        } else
#endif
        if (rl_client != RL_NONE) {
            rl_close(c);
        } else {
            int on = 1;
            rl_free(c);
            setsockopt(c, IPPROTO_TCP, TCP_NODELAY, (const char *)&on, sizeof on);
#ifdef SO_NOSIGPIPE
            setsockopt(c, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
#endif
            rl_client = c;
        }
    }
    if (rl_client == RL_NONE) return 0;
    n = (int)recv(rl_client, (char *)rl_in + rl_got, sizeof rl_in - rl_got, 0);
    if (n == 0 || (n < 0 && !rl_later())) {
        rl_drop();
        return 3;
    }
    if (n > 0) rl_got += (size_t)n;
    while (rl_got >= 8) {
        uint32_t kind = get32(rl_in), len = get32(rl_in + 4);
        const unsigned char *d = rl_in + 8;
        unsigned char *p;
        if (len > RL_MOST) {
            rl_drop();
            return 3;
        }
        if (rl_got < 8 + (size_t)len) break;
        if (kind == 1) {
            p = rl_frame(1, 48);
            if (p != NULL) {
                put32(p, 1);
                put32(p + 4, RL_SIGNALS);
                put32(p + 8, RL_PARAMS);
                put32(p + 12, (uint32_t)run);
                put64(p + 16, RL_CHECKSUM);
                put_real(p + 24, E1_START);
                put_real(p + 32, E1_STEP);
                put_real(p + 40, stop);
            }
        } else if (kind == 2) {
            uint32_t first = len >= 4 ? get32(d) : 0, k = len >= 4 ? (len - 4) / 8 : 0;
            if (len < 4 || (len - 4) % 8 != 0 || k > RL_PARAMS || first > RL_PARAMS - k) {
                rl_text(9, "There are no such parameters.");
            } else {
                for (uint32_t j = 0; j < k; j++) rl_param[first + j] = get_real(d + 4 + 8 * j);
                rl_set(rl_param);
                rl_text(2, "");
            }
        } else if (kind == 3) {
            if (run) rl_text(9, "The model is already running.");
            else { rl_text(2, ""); asked = 1; }
        } else if (kind == 4) {
            rl_text(2, "");
            asked = 2;
        } else if (kind == 5) {
            rl_drop();
            return 3;
        } else {
            rl_text(9, "Unknown kind of message.");
        }
        rl_got -= 8 + (size_t)len;
        memmove(rl_in, rl_in + 8 + len, rl_got);
    }
    return asked;
}
static rl_socket rl_listen(const char *host, int port)
{
    struct sockaddr_in a;
    socklen_t n = sizeof a;
    int on = 1;
    rl_socket s = socket(AF_INET, SOCK_STREAM, 0);
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((unsigned short)port);
    if (s == RL_NONE) return RL_NONE;
#ifndef _WIN32
    setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
#else
    (void)on;
#endif
    if (inet_pton(AF_INET, host, &a.sin_addr) != 1 || bind(s, (struct sockaddr *)&a, sizeof a) != 0 || listen(s, 4) != 0 || getsockname(s, (struct sockaddr *)&a, &n) != 0) {
        rl_close(s);
        return RL_NONE;
    }
    rl_free(s);
    printf("Listening on %s:%d\n", host, (int)ntohs(a.sin_port));
    fflush(stdout);
    return s;
}

int main(int argc, char **argv)
{
    const char *host = "127.0.0.1";
    int port = 45871, wait = 0, once = 0, fast = 1, run, r = 0, seen = 0;
    double stop = E1_STOP, begun;
    int64_t steps = 0;
    rl_socket s;
#ifdef _WIN32
    WSADATA wsa;
    WSAStartup(MAKEWORD(2, 2), &wsa);
#else
    signal(SIGPIPE, SIG_IGN);
#endif
    for (int k = 1; k < argc; k++) {
        const char *a = argv[k], *v = k + 1 < argc ? argv[k + 1] : NULL;
        if (strcmp(a, "-w") == 0) wait = 1;
        else if (strcmp(a, "-once") == 0) once = 1;
        else if (strcmp(a, "-fast") == 0) fast = 1;
        else if (strcmp(a, "-realtime") == 0) fast = 0;
        else if (strcmp(a, "-port") == 0 && v != NULL && atoi(v) >= 0 && atoi(v) < 65536) { port = atoi(v); k++; }
        else if (strcmp(a, "-host") == 0 && v != NULL) { host = v; k++; }
        else if (strcmp(a, "-tf") == 0 && v != NULL) { stop = strcmp(v, "inf") == 0 ? HUGE_VAL : atof(v); k++; }
        else {
            fprintf(stderr, "Usage: %s [-w] [-once] [-port n] [-host address] [-tf seconds] [-fast | -realtime]\n  -w     wait until the client starts the model\n  -once  end when the client goes\n", argv[0]);
            return 2;
        }
    }
    s = rl_listen(host, port);
    if (s == RL_NONE) {
        fprintf(stderr, "Cannot listen on %s:%d.\n", host, port);
        return 2;
    }
    rl_set(rl_param);
    e1_initialize();
    run = !wait;
    begun = rl_now();
    for (;;) {
        double due = begun + (double)steps * E1_STEP;
        int asked, over = 0;
        const char *why = "";
        if (!run) rl_wait(s, 0.2);
        else if (!fast && due > rl_now()) rl_wait(s, due - rl_now() < 0.05 ? due - rl_now() : 0.05);
        else if (fast && rl_client != RL_NONE && rl_kept > sizeof rl_out / 2) rl_wait(s, 0.05);
        /* Asking the system costs more than most steps. */
        asked = run && fast && steps % 16 != 0 && rl_kept <= sizeof rl_out / 2 ? 0 : rl_serve(s, run, stop);
        seen |= rl_client != RL_NONE;
        if (asked == 3 && once) break;
        if (asked == 1) {
            e1_terminate();
            rl_set(rl_param);
            e1_initialize();
            steps = 0;
            run = 1;
            begun = rl_now();
            continue;
        }
        if (run && asked != 2 && (fast ? rl_client == RL_NONE || rl_kept <= sizeof rl_out / 2 : rl_now() >= due)) {
            unsigned char *p;
            double t = e1_M.t;
            if (t > stop + 1e-9 * E1_STEP) {
                over = 1;
            } else {
                e1_step();
                steps++;
                /* A slow client loses rows; the model does not wait for it. */
                p = rl_frame(3, RL_ROW);
                if (p != NULL) {
                    double y[RL_SIGNALS + 1];
                    rl_signals(y);
                    put_real(p, t);
                    for (int k = 0; k < RL_SIGNALS; k++) put_real(p + 8 + 8 * k, y[k]);
                }
                if (e1_M.error != NULL) {
                    why = e1_M.error;
                    over = 1;
                } else if (e1_M.stop || e1_M.t > stop + 1e-9 * E1_STEP) {
                    over = 1;
                }
            }
        }
        if (over || (asked == 2 && run)) {
            run = 0;
            if (why[0] != 0) {
                fprintf(stderr, "%s (time %g)\n", why, e1_M.t);
                r = 1;
            }
            /* The end must not get lost. */
            for (int k = 0; k < 100 && rl_client != RL_NONE && rl_kept + 1100 > sizeof rl_out; k++) {
                rl_wait(s, 0.05);
                rl_flush();
            }
            rl_text(4, why);
            if (!wait) {
                for (int k = 0; k < 100 && rl_client != RL_NONE && rl_kept > 0; k++) {
                    rl_flush();
                    rl_wait(s, 0.02);
                }
                break;
            }
        }
        if (!run || !fast || steps % 16 == 0 || rl_kept > sizeof rl_out / 2) rl_flush();
    }
    (void)seen;
    rl_drop();
    rl_close(s);
    e1_terminate();
    return r;
}
