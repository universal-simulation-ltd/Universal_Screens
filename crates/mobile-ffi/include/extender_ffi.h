/*
 * extender_ffi.h — C ABI for the ExtenderScreen mobile client core.
 *
 * Links against the `extender-mobile-ffi` crate (staticlib for iOS, cdylib for
 * Android). A native shell connects, pulls encoded frames, and pushes input;
 * decoding is done on the platform (VideoToolbox / MediaCodec).
 *
 * All byte buffers handed out are Annex-B (start-code-delimited NAL units): a
 * Start event carries the parameter sets (SPS/PPS), each Frame event carries the
 * frame's NALs. On a keyframe, prepend the stored parameter sets before decode.
 *
 * Threading: call extender_session_next_event from a single consumer thread; the
 * extender_send_* calls may come from any thread. Free every non-NULL event with
 * extender_event_free and the session with extender_session_free.
 */
#ifndef EXTENDER_FFI_H
#define EXTENDER_FFI_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ExtenderSession ExtenderSession;
typedef struct ExtenderEvent ExtenderEvent;

typedef enum {
  EXTENDER_EVENT_START = 0,      /* width/height/codec valid; data = Annex-B param sets */
  EXTENDER_EVENT_FRAME = 1,      /* pts/keyframe/data valid; data = Annex-B NAL units   */
  EXTENDER_EVENT_SNAPSHOT = 2,   /* slide preview: width/height/slot valid; data = JPEG */
  EXTENDER_EVENT_HOSTINFO = 3,   /* host identity; data = UTF-8 "os\nname"               */
  EXTENDER_EVENT_WINDOWLIST = 4, /* open windows; data = UTF-8 "id\ttitle" lines         */
  EXTENDER_EVENT_FOCUS = 5,      /* where typing lands; data = 4 LE u16 x,y,w,h in
                                    1/65535ths of the frame; all zero = not known      */
  EXTENDER_EVENT_OPEN_KEYBOARD = 6, /* a click put the cursor in a text field; no data  */
  EXTENDER_EVENT_POINTER_FOLLOWS_TAPS = 7, /* the host puts its pointer where an absolute
                                              move says: a tap may click there; no data  */
} ExtenderEventKind;

typedef enum {
  EXTENDER_TOUCH_BEGAN = 0,
  EXTENDER_TOUCH_MOVED = 1,
  EXTENDER_TOUCH_ENDED = 2,
  EXTENDER_TOUCH_CANCELLED = 3,
} ExtenderTouchPhase;

typedef enum {
  EXTENDER_MOUSE_LEFT = 0,
  EXTENDER_MOUSE_RIGHT = 1,
  EXTENDER_MOUSE_MIDDLE = 2,
} ExtenderMouseButton;

/* --- pairing --- */

/* Keep this client's pairing keys (its long-term key and the hosts it has
 * paired with) in the folder `dir`, so a paired host reconnects with no code.
 * Call once, before the first connect. NULL restores the default, which on iOS
 * is the app's Library/Application Support — so iOS need not call it. */
void extender_set_pairing_dir(const char *dir);

/* Whether this device holds a pairing with the host at `addr` (a saved row's
 * "host:port"), so the row can offer "Forget this computer". */
bool extender_is_paired(const char *addr);

/* "Forget this computer": drop the pairing with the host at `addr`, so the next
 * connection to it needs its code. Every other pairing is kept. True if one was
 * dropped. The host still lists this device until its own Forget is used. */
bool extender_forget_host(const char *addr);

/* --- session lifecycle --- */

/* capture_mode for extender_session_connect. */
#define EXTENDER_CAPTURE_VIRTUAL 0      /* virtual second screen (extend) */
#define EXTENDER_CAPTURE_MIRROR 1       /* mirror the host's primary display */
#define EXTENDER_CAPTURE_CONTROL_ONLY 2 /* input only, no video (clicker) */

/* Connect to "host:port" with the given capture_mode (see EXTENDER_CAPTURE_*).
 * Unknown values fall back to virtual. `pin` is the host's 4-digit pairing code
 * (0 = none). `device_name` is an optional human-readable name (e.g. "James's
 * iPhone") the host can use to label the virtual display; pass NULL or "" for
 * none. NULL on failure. */
ExtenderSession *extender_session_connect(const char *addr, uint32_t width,
                                          uint32_t height, uint32_t capture_mode,
                                          uint32_t pin, const char *device_name);

/* Why the last extender_session_connect ON THIS THREAD returned NULL (read it
 * on the same thread, straight after). 0 after a success. The shell maps each
 * to its own translated sentence; never show Rust's error text. */
#define EXTENDER_PROBLEM_NONE 0
#define EXTENDER_PROBLEM_OTHER 1
#define EXTENDER_PROBLEM_BAD_ADDRESS 2  /* the address can't be looked up */
#define EXTENDER_PROBLEM_UNREACHABLE 3  /* nothing accepted the connection */
#define EXTENDER_PROBLEM_NO_ANSWER 4    /* accepted, then silence */
#define EXTENDER_PROBLEM_DROPPED 5      /* the host hung up during setup */
#define EXTENDER_PROBLEM_WRONG_CODE 6
#define EXTENDER_PROBLEM_HOST_LOCKED 7  /* see extender_last_connect_wait_seconds */
#define EXTENDER_PROBLEM_NEEDS_CODE 8   /* not paired (or forgotten); no code given */
#define EXTENDER_PROBLEM_UNKNOWN_HOST 9 /* not a computer this device paired with */
#define EXTENDER_PROBLEM_OLDER_HOST 10  /* host runs v0.3 or older: update it */
#define EXTENDER_PROBLEM_UNSUPPORTED 11 /* a different handshake version */
int32_t extender_last_connect_problem(void);
/* For EXTENDER_PROBLEM_HOST_LOCKED: seconds until the host takes another code. */
uint32_t extender_last_connect_wait_seconds(void);

/* Block for the next event; NULL when the stream ends. Free with
 * extender_event_free. */
ExtenderEvent *extender_session_next_event(ExtenderSession *session);

void extender_session_free(ExtenderSession *session);

/* --- event accessors --- */

ExtenderEventKind extender_event_kind(const ExtenderEvent *event);
uint32_t extender_event_width(const ExtenderEvent *event);
uint32_t extender_event_height(const ExtenderEvent *event);
uint32_t extender_event_codec(const ExtenderEvent *event); /* 0 = H.264, 1 = HEVC */
/* Snapshot slide slot: 0 = current, -1 = previous, +1 = next. */
int32_t extender_event_slot(const ExtenderEvent *event);
bool extender_event_keyframe(const ExtenderEvent *event);
int64_t extender_event_pts_value(const ExtenderEvent *event);
int32_t extender_event_pts_timescale(const ExtenderEvent *event);
/* Annex-B bytes; writes length to *len. Valid until extender_event_free. */
const uint8_t *extender_event_data(const ExtenderEvent *event, size_t *len);
void extender_event_free(ExtenderEvent *event);

/* --- upstream input (x/y normalized [0,1] from top-left) --- */

void extender_send_mouse_move(ExtenderSession *session, float x, float y);
/* Relative cursor move in pixels (trackpad) — needs no display geometry. */
void extender_send_mouse_move_relative(ExtenderSession *session, float dx, float dy);
void extender_send_mouse_button(ExtenderSession *session,
                                ExtenderMouseButton button, bool pressed);
void extender_send_scroll(ExtenderSession *session, float dx, float dy);
void extender_send_touch(ExtenderSession *session, uint32_t id,
                         ExtenderTouchPhase phase, float x, float y);
void extender_send_secondary_click(ExtenderSession *session, float x, float y);
void extender_send_pinch(ExtenderSession *session, float scale);
void extender_send_text(ExtenderSession *session, const char *text);

/* Key by USB-HID keyboard usage id; pressed = down/up (send down then up for a
 * tap). Common presentation-clicker keys are defined below. */
void extender_send_key(ExtenderSession *session, uint32_t hid_code, bool pressed);

/* --- clicker controls --- */

/* Pre-scan the open document for next-slide look-ahead (Snapshot events follow). */
void extender_send_scan_deck(ExtenderSession *session);
/* (Re)request the host's window list (a WindowList event follows). */
void extender_send_list_windows(ExtenderSession *session);
/* Bring the host window `id` (from a WindowList) to the foreground; start_show
 * also starts its slideshow (F5). */
void extender_send_focus_window(ExtenderSession *session, int64_t id, bool start_show);

#define EXTENDER_KEY_PAGE_UP 0x4B   /* previous slide */
#define EXTENDER_KEY_PAGE_DOWN 0x4E /* next slide     */
#define EXTENDER_KEY_LEFT 0x50      /* previous slide (arrow) */
#define EXTENDER_KEY_RIGHT 0x4F     /* next slide (arrow)     */
#define EXTENDER_KEY_HOME 0x4A      /* first slide */
#define EXTENDER_KEY_END 0x4D       /* last slide  */
#define EXTENDER_KEY_ESCAPE 0x29    /* end slideshow */
#define EXTENDER_KEY_F5 0x3E        /* start slideshow (PowerPoint) */
#define EXTENDER_KEY_B 0x05         /* blank (PowerPoint) */
#define EXTENDER_KEY_PERIOD 0x37    /* blank (Keynote/Google Slides) */

#ifdef __cplusplus
}
#endif

#endif /* EXTENDER_FFI_H */
