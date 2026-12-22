/* SPDX-License-Identifier: GPL-3.0-or-later */
#ifndef SILKY_MOBILE_H
#define SILKY_MOBILE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The C interface of the Silky engine runtime for app hosts
 * (crates/mikage-silky).
 *
 * A session runs one game: open it, give it a view to draw into, then call
 * silky_step once per display frame (CADisplayLink) and pass the input on.
 * The engine draws with Metal (wgpu) into the view's CAMetalLayer, fitted
 * with black bars. Sound is pulled by the host: render silky_audio_render
 * from its audio callback.
 *
 * Every call except silky_audio_render belongs on the thread that opened
 * the session (the main thread). Strings are UTF-8 and borrowed for the
 * duration of the call. No call unwinds into the host: a failure comes back
 * as a return value and a message in silky_last_error. */

#define SILKY_ABI_VERSION 1u

typedef struct SilkySession SilkySession;
typedef struct SilkyAudio SilkyAudio;

typedef struct {
    uint32_t struct_size;   /* sizeof(SilkyConfig) */
    const char *game_dir;   /* the folder with the .arc files */
    const char *save_dir;   /* saves and settings, or NULL for <game_dir>/savedata
                               (created when missing) */
    uint32_t language;      /* one of SILKY_LANGUAGE_*; AUTOMATIC is the game's
                               first language */
} SilkyConfig;

enum {
    SILKY_LANGUAGE_AUTOMATIC = 0,
    SILKY_LANGUAGE_ENGLISH = 1,
    SILKY_LANGUAGE_SIMPLIFIED_CHINESE = 2,
    SILKY_LANGUAGE_TRADITIONAL_CHINESE = 3,
    SILKY_LANGUAGE_JAPANESE = 4,
};

enum {
    SILKY_RUNNING = 0,
    SILKY_ENDED = 1,   /* the game quit */
    SILKY_FAILED = 2,  /* see silky_last_error. The last frame stays on screen. */
};

enum {
    SILKY_POINTER_MOVE = 0,
    SILKY_POINTER_LEFT_DOWN = 1,
    SILKY_POINTER_LEFT_UP = 2,
    SILKY_POINTER_RIGHT_DOWN = 3,   /* ignored */
    SILKY_POINTER_RIGHT_UP = 4,     /* the secondary click: hides the window, goes back */
};

/* Commands of the app's button bar (the app's GameCommand raw values), for
 * silky_command. */
enum {
    SILKY_COMMAND_AUTO = 1,        /* toggles auto mode */
    SILKY_COMMAND_SKIP = 2,        /* toggles skip mode */
    SILKY_COMMAND_QUICK_SAVE = 3,
    SILKY_COMMAND_QUICK_LOAD = 4,
    SILKY_COMMAND_BACKLOG = 5,
    SILKY_COMMAND_SAVE = 6,        /* opens the save screen */
    SILKY_COMMAND_LOAD = 7,        /* opens the load screen */
};

/* Bits of silky_control_state (the app's GameControlState). */
enum {
    SILKY_CONTROL_AUTO_ON = 1 << 0,
    SILKY_CONTROL_SKIP_ON = 1 << 1,
    SILKY_CONTROL_CAN_AUTO = 1 << 8,
    SILKY_CONTROL_CAN_SKIP = 1 << 9,
    SILKY_CONTROL_CAN_QUICK_SAVE = 1 << 10,
    SILKY_CONTROL_CAN_QUICK_LOAD = 1 << 11,
    SILKY_CONTROL_CAN_BACKLOG = 1 << 12,
    SILKY_CONTROL_CAN_SAVE = 1 << 13,
    SILKY_CONTROL_CAN_LOAD = 1 << 14,
    SILKY_CONTROL_WANTS_ARROWS = 1 << 24,  /* the game uses the arrow keys */
    SILKY_CONTROL_WANTS_TEXT = 1 << 25,    /* a screen takes typed text */
};

uint32_t silky_abi_version(void);

/* The last error on this thread, or "" when none. Valid until the next call
 * on this thread. */
const char *silky_last_error(void);

/* Engine log records: level 1 error, 2 warn, 3 info, 4 debug. Strings are
 * valid during the call; any thread. NULL stops them. Records include the
 * game and language opened, and each engine call the runtime does not carry
 * out yet (once per call), which is what a compatibility report needs. */
typedef void (*silky_log_callback)(int32_t level, const char *target, const char *message, void *ctx);
void silky_set_log_callback(silky_log_callback cb, void *ctx, int32_t max_level);

/* Fonts for the sessions opened after the call: a TTF, OTF or TTC file. They
 * are searched in the order registered, so put the one with the wanted glyph
 * style first and fallbacks (CJK, symbols) after. Returns 0, or -1 when the
 * file is missing. silky_open fails without a font. */
int32_t silky_register_font(const char *path);
void silky_clear_fonts(void);

/* The languages the folder offers, as a bit mask of 1 << SILKY_LANGUAGE_x;
 * 0 when it is not a Silky game. A fan translation folder next to the
 * archives (kimaten2_chs) adds SILKY_LANGUAGE_SIMPLIFIED_CHINESE. */
uint32_t silky_game_languages(const char *game_dir);

/* Opens and starts a game. NULL on failure (see silky_last_error): not a
 * Silky game, no font registered, a language the game does not have. */
SilkySession *silky_open(const SilkyConfig *config);

/* The game's screen size in pixels (1280 x 720 for most games). */
void silky_screen_size(const SilkySession *s, uint32_t *w, uint32_t *h);

/* Draw into ui_view, a UIView whose layer is a CAMetalLayer, of
 * width_px x height_px drawable pixels. Call again after the size changed.
 * The view must outlive the session or silky_detach_surface. Returns 0, or
 * -1 on failure (see silky_last_error). */
int32_t silky_set_surface(SilkySession *s, void *ui_view, uint32_t width_px, uint32_t height_px);
void silky_detach_surface(SilkySession *s);

/* Advances the game clock by dt_ms (at most 250), runs the game, and draws
 * and presents when the picture changed. Returns SILKY_RUNNING, SILKY_ENDED
 * or SILKY_FAILED. */
int32_t silky_step(SilkySession *s, uint32_t dt_ms);

/* The pointer, in drawable pixels of the surface, as one of
 * SILKY_POINTER_*. A point far outside the surface (the app sends
 * -100000, -100000 to cancel a touch) only moves the pointer. */
void silky_pointer(SilkySession *s, int32_t phase, float x, float y);
/* Mouse wheel: positive notches up (towards older text), negative down. */
void silky_wheel(SilkySession *s, int32_t notches);
/* Windows virtual-key code, down or up: 0x0D Enter, 0x20 Space (goes on),
 * 0x1B Escape, 0x2E Delete, 0x08 Backspace, 0x60 keypad 0, 0x25..0x28
 * arrows (held arrows walk on 同級生 Remake's map), 0x10 Shift and 0x11
 * Ctrl (faster walking; held Ctrl also skips messages, read or not). */
void silky_key(SilkySession *s, int32_t vk, int32_t down);
/* Typed text, where SILKY_CONTROL_WANTS_TEXT is set (the name entry). */
void silky_text(SilkySession *s, const char *utf8);
/* A command of the button bar (SILKY_COMMAND_*). Returns 1 when it did
 * something, 0 when it is not possible now (see silky_control_state). */
int32_t silky_command(SilkySession *s, int32_t command);
/* SILKY_CONTROL_* bits: which modes are on and which commands would work
 * now. Changes with the game's state; poll it after each step. */
uint32_t silky_control_state(const SilkySession *s);
/* The app left (0) or regained (1) the foreground: held keys are released
 * and the settings are written. */
void silky_set_focused(SilkySession *s, int32_t focused);

/* Sound: an output the host pulls from its audio callback. Render at
 * silky_audio_sample_rate() (48000 Hz). silky_audio_render may run on a
 * real-time audio thread, one thread at a time. Release the output after
 * silky_close. */
SilkyAudio *silky_audio(SilkySession *s);
uint32_t silky_audio_sample_rate(void);
/* Writes frames interleaved stereo float samples (2 * frames floats). */
void silky_audio_render(SilkyAudio *a, float *out, uint32_t frames);
void silky_audio_release(SilkyAudio *a);

/* Writes the settings and ends the session. */
void silky_close(SilkySession *s);

#ifdef __cplusplus
}
#endif

#endif
