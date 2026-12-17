/* SPDX-License-Identifier: GPL-3.0-or-later */
#ifndef BSXX_MOBILE_H
#define BSXX_MOBILE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The C interface of the BSXX runtime for app hosts (crates/bsxx-mobile).
 *
 * A session runs one game: open it, then call bsxx_step once per display
 * frame (CADisplayLink), show the picture bsxx_frame gives and pass the
 * input on. The runtime draws on the CPU: the picture is the game's screen
 * as RGBA bytes, which the host scales into its view. Sound is pulled by
 * the host: render bsxx_audio_render from its audio callback.
 *
 * A game is a folder with bsxx.dat (also in a subfolder, such as Files/ of
 * the installer layout) or a package disc image (.iso, ISO 9660 / Joliet /
 * UDF) read as it is, nothing extracted. A folder that holds such an image
 * and no bsxx.dat opens the image.
 *
 * Every call except bsxx_audio_render belongs on the thread that opened
 * the session (the main thread). Strings are UTF-8 and borrowed for the
 * duration of the call. No call unwinds into the host: a failure comes back
 * as a return value and a message in bsxx_last_error. */

#define BSXX_ABI_VERSION 1u

typedef struct BsxxSession BsxxSession;
typedef struct BsxxAudio BsxxAudio;

typedef struct {
    uint32_t struct_size;   /* sizeof(BsxxConfig) */
    const char *game_path;  /* the game folder, or a disc image. A disc
                               image is played with the folder around it
                               laid over it: loose files there (a patch's
                               bsxx.dat, bsxx.cfg, ...) and in a subfolder
                               holding bsxx.dat replace the image's. */
    const char *save_dir;   /* saves and settings (common.dat, no001...), or
                               NULL for the game's own save folder. A folder
                               that does not exist yet is created, and the
                               original's save folder is copied into it. */
} BsxxConfig;

enum {
    BSXX_RUNNING = 0,
    BSXX_ENDED = 1,   /* the game quit */
    BSXX_FAILED = 2,  /* see bsxx_last_error. The last frame stays. */
};

enum {
    BSXX_POINTER_MOVE = 0,
    BSXX_POINTER_LEFT_DOWN = 1,
    BSXX_POINTER_LEFT_UP = 2,
    BSXX_POINTER_RIGHT_DOWN = 3,   /* the right click: hides the window, goes back */
    BSXX_POINTER_RIGHT_UP = 4,
};

/* Keys for bsxx_key. */
enum {
    BSXX_KEY_ENTER = 1,
    BSXX_KEY_ESCAPE = 2,   /* asks to quit, ends a movie */
    BSXX_KEY_UP = 3,
    BSXX_KEY_DOWN = 4,
    BSXX_KEY_LEFT = 5,
    BSXX_KEY_RIGHT = 6,
    BSXX_KEY_SPACE = 7,
    BSXX_KEY_TAB = 8,      /* hides the window */
    BSXX_KEY_PAGE_UP = 9,  /* backlog */
    BSXX_KEY_PAGE_DOWN = 10,
    BSXX_KEY_CTRL = 11,    /* held: skip. Send down and up. */
    BSXX_KEY_F6 = 12,      /* status screen */
    BSXX_KEY_F7 = 13,      /* dress screen */
};

/* Commands of the app's button bar (the app's GameCommand raw values), for
 * bsxx_command. They do what the game menu's buttons do. */
enum {
    BSXX_COMMAND_AUTO = 1,        /* toggles auto mode */
    BSXX_COMMAND_SKIP = 2,        /* toggles skip */
    BSXX_COMMAND_QUICK_SAVE = 3,
    BSXX_COMMAND_QUICK_LOAD = 4,
    BSXX_COMMAND_BACKLOG = 5,
    BSXX_COMMAND_SAVE = 6,        /* opens the save screen */
    BSXX_COMMAND_LOAD = 7,        /* opens the load screen */
};

/* Bits of bsxx_control_state (the app's GameControlState). */
enum {
    BSXX_CONTROL_AUTO_ON = 1 << 0,
    BSXX_CONTROL_SKIP_ON = 1 << 1,
    BSXX_CONTROL_CAN_AUTO = 1 << 8,
    BSXX_CONTROL_CAN_SKIP = 1 << 9,
    BSXX_CONTROL_CAN_QUICK_SAVE = 1 << 10,
    BSXX_CONTROL_CAN_QUICK_LOAD = 1 << 11,
    BSXX_CONTROL_CAN_BACKLOG = 1 << 12,
    BSXX_CONTROL_CAN_SAVE = 1 << 13,
    BSXX_CONTROL_CAN_LOAD = 1 << 14,
};

/* Kinds of font for bsxx_register_font. */
enum {
    BSXX_FONT_JAPANESE_SANS = 0,
    BSXX_FONT_JAPANESE_SERIF = 1,
    BSXX_FONT_CHINESE_SANS = 2,
    BSXX_FONT_CHINESE_SERIF = 3,
};

uint32_t bsxx_abi_version(void);

/* The last error on this thread, or "" when none. Valid until the next call
 * on this thread. */
const char *bsxx_last_error(void);

/* Log records: level 1 error, 2 warn, 3 info, 4 debug. Strings are valid
 * during the call; any thread. NULL stops them. Records include the game,
 * image, fonts and save folder opened, and each engine call the runtime
 * does not carry out (once per kind), which a compatibility report needs. */
typedef void (*bsxx_log_callback)(int32_t level, const char *target, const char *message, void *ctx);
void bsxx_set_log_callback(bsxx_log_callback cb, void *ctx, int32_t max_level);

/* Fonts for the sessions opened after the call: a TTF, OTF or TTC file and
 * the face in it (0 for the first), of one of the BSXX_FONT_* kinds. The
 * games name a Windows face (ＭＳ 明朝); the session orders the faces by
 * the language of the game's text (Chinese faces first for a Chinese text)
 * and the style of the named face (serif first for Mincho). Returns 0, or -1
 * when the file is missing or not a font. */
int32_t bsxx_register_font(const char *path, uint32_t face, uint32_t kind);
void bsxx_clear_fonts(void);

/* 1 when the folder or image is a BSXX game (it or an image in it holds
 * bsxx.dat), else 0. */
int32_t bsxx_probe(const char *path);

/* Opens and starts a game. NULL on failure (see bsxx_last_error). */
BsxxSession *bsxx_open(const BsxxConfig *config);

/* The game's screen size in pixels ([main window] of bsxx.cfg, 800 x 600
 * when it names none). */
void bsxx_screen_size(const BsxxSession *s, uint32_t *w, uint32_t *h);

/* Advances the game clock by dt_ms (at most 100), runs the game, mixes its
 * sound and draws. Returns BSXX_RUNNING, BSXX_ENDED or BSXX_FAILED. */
int32_t bsxx_step(BsxxSession *s, uint32_t dt_ms);

/* The picture: width * height * 4 bytes of RGBA (alpha can be ignored),
 * rows top first. Valid until the next bsxx_step or bsxx_close. Returns 1
 * when it changed since the last call, else 0. */
int32_t bsxx_frame(BsxxSession *s, const uint8_t **rgba, uint32_t *w, uint32_t *h);

/* The pointer, in game pixels, as one of BSXX_POINTER_*. A point outside
 * the screen (the app sends -100000, -100000 to cancel a touch) only moves
 * the pointer. */
void bsxx_pointer(BsxxSession *s, int32_t phase, float x, float y);
/* Mouse wheel: positive notches up (opens and scrolls the backlog),
 * negative down. */
void bsxx_wheel(BsxxSession *s, int32_t notches);
/* A key (BSXX_KEY_*) down (1) or up (0). Only Ctrl does something on up. */
void bsxx_key(BsxxSession *s, int32_t key, int32_t down);
/* A command of the button bar (BSXX_COMMAND_*). Returns 1 when it did
 * something, 0 when it is not possible now (see bsxx_control_state). */
int32_t bsxx_command(BsxxSession *s, int32_t command);
/* BSXX_CONTROL_* bits: which modes are on and which commands would work
 * now. Changes with the game's state; poll it after each step. */
uint32_t bsxx_control_state(const BsxxSession *s);
/* The app left (0) or regained (1) the foreground: held buttons and Ctrl
 * are released and the settings (common.dat) are written. */
void bsxx_set_focused(BsxxSession *s, int32_t focused);

/* Sound: an output the host pulls from its audio callback. Render at
 * bsxx_audio_sample_rate() (48000 Hz). bsxx_audio_render may run on a
 * real-time audio thread, one thread at a time. Release the output after
 * bsxx_close. */
BsxxAudio *bsxx_audio(BsxxSession *s);
uint32_t bsxx_audio_sample_rate(void);
/* Writes frames interleaved stereo float samples (2 * frames floats). */
void bsxx_audio_render(BsxxAudio *a, float *out, uint32_t frames);
void bsxx_audio_release(BsxxAudio *a);

/* Writes the settings (common.dat) and ends the session. */
void bsxx_close(BsxxSession *s);

#ifdef __cplusplus
}
#endif

#endif
