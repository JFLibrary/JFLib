/* Native Android host boundary. All callbacks run on the Java UI thread.
 * Rust owns widgets, layout, fonts, state and pixels; Java owns the Android View/IME.
 * Rust asks Java synchronously through jfgui_host_call (GalleryHost.call: the ContentResolver,
 * the clipboard, the secret store; lib/plat/android_host.rs) and starts the system's picker through
 * jfgui_host_request (GalleryHost.request), whose answer comes back in GalleryHost.nativeResult.
 * The app's other threads wake the UI thread through an eventfd (jfgui_wake_fd, lib/plat/android_thread.rs)
 * that the UI thread's looper watches: its callback asks GalleryActivity for a frame, whose tick
 * delivers the wake-up (docs/ANDROID.md, decision 4).
 */
#include <jni.h>
#include <android/bitmap.h>
#include <android/looper.h>
#include <android/native_window_jni.h>
#include <pthread.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

extern uintptr_t jfgui_buffer(uint32_t length);
extern int32_t jfgui_start(int32_t width, int32_t height, int32_t dpi, uint32_t args_len);
extern void jfgui_tick(uint32_t time_ms);
extern void jfgui_input(uint32_t time_ms);
extern uint32_t jfgui_event(uint32_t type, uint32_t button, uint32_t mods, uint32_t window,
                             int32_t x, int32_t y, uint32_t data);
extern uint32_t jfgui_text(uint32_t length);
extern uint32_t jfgui_env(uint32_t length);
extern uint32_t jfgui_screens(uint32_t length);
extern uint32_t jfgui_complete(uint32_t id, int32_t status);
extern uint32_t jfgui_frame_delay(void);
extern uint32_t jfgui_editor_snapshot(void);
extern uintptr_t jfgui_editor_data(void);
extern uint32_t jfgui_editor_replace(uint32_t id, uint32_t length, uint32_t anchor, uint32_t caret);
extern uint32_t jfgui_preedit(uint32_t length, uint32_t caret);
extern uint32_t jfgui_a11y(uint32_t on);
extern uint32_t jfgui_a11y_act(uint32_t win, uint32_t key_lo, uint32_t key_hi, uint32_t act, int32_t a, int32_t b,
                               double value, uint32_t length);
extern uint32_t jfgui_a11y_take(void);
extern uintptr_t jfgui_a11y_data(void);
extern uintptr_t jfgui_reply(uint32_t length);
extern uint32_t jfgui_file_result(uint32_t id, int32_t status, uint32_t length);
extern void jfgui_content_changed(void);
extern uint32_t jfgui_gpu_surface(uintptr_t window);
extern uint64_t jfgui_present_frames(void);
extern uint32_t jfgui_gpu_test(uint32_t op);
extern uintptr_t jfgui_response(void);
extern int32_t jfgui_wake_fd(void);

static JNIEnv *target_env;
static jobject target_bitmap;
static AndroidBitmapInfo target_info;
static int started, last_width, last_height, last_dpi, ime_visible, presented;
static int a11y_wanted = -1; /* the accessibility mirror asked for before the app started (2: on) */
static uint64_t epoch_ms;
/* GalleryHost: call(int, byte[]) -> byte[], request(int, int, byte[]) -> boolean */
static JavaVM *java_vm;
static jclass host_class;
static jmethodID host_call, host_request;
/* GalleryActivity.frameNow(): a frame from the Choreographer (the wake-up's callback) */
static jclass activity_class;
static jmethodID activity_frame;

JNIEXPORT jint JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    JNIEnv *env;
    java_vm = vm;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    jclass activity = (*env)->FindClass(env, "org/jflib/gallery/GalleryActivity");
    if (activity) {
        activity_frame = (*env)->GetStaticMethodID(env, activity, "frameNow", "()V");
        if (activity_frame) activity_class = (jclass)(*env)->NewGlobalRef(env, activity);
        (*env)->DeleteLocalRef(env, activity);
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
        activity_class = NULL;
    }
    /* FindClass in JNI_OnLoad sees the app's classes (the loader of System.loadLibrary's caller) */
    jclass found = (*env)->FindClass(env, "org/jflib/gallery/GalleryHost");
    if (!found) {
        (*env)->ExceptionClear(env); /* a host without services: every request is Unsupported */
        return JNI_VERSION_1_6;
    }
    host_class = (jclass)(*env)->NewGlobalRef(env, found);
    host_call = (*env)->GetStaticMethodID(env, found, "call", "(I[B)[B");
    host_request = (*env)->GetStaticMethodID(env, found, "request", "(II[B)Z");
    if ((*env)->ExceptionCheck(env) || !host_call || !host_request) {
        (*env)->ExceptionClear(env);
        host_class = NULL;
    }
    (*env)->DeleteLocalRef(env, found);
    return JNI_VERSION_1_6;
}
static JNIEnv *host_env(void) {
    JNIEnv *env;
    if (!java_vm || !host_class || (*java_vm)->GetEnv(java_vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return NULL;
    return env;
}
/* The same for a thread of the app's own (plat::thread_spawn), which the Java VM does not know: attached here, and
 * detached when it ends (a thread that ends attached aborts the process). */
static pthread_key_t attached;
static pthread_once_t attached_once = PTHREAD_ONCE_INIT;
static int attached_ok;
static void detach_thread(void *vm) { (void)vm; (*java_vm)->DetachCurrentThread(java_vm); }
static void make_attached(void) { attached_ok = pthread_key_create(&attached, detach_thread) == 0; }
static JNIEnv *host_env_any_thread(void) {
    JNIEnv *env = host_env();
    if (env || !java_vm || !host_class) return env;
    if (pthread_once(&attached_once, make_attached) != 0 || !attached_ok) return NULL;
    if ((*java_vm)->AttachCurrentThreadAsDaemon(java_vm, &env, NULL) != JNI_OK) return NULL;
    if (pthread_setspecific(attached, java_vm) != 0) { (*java_vm)->DetachCurrentThread(java_vm); return NULL; }
    return env;
}
/* Questions that any thread may ask: GalleryAudio.CALL_MICROPHONE (an app records on a thread of its own).  The
 * others belong to the UI thread, which the Java side's classes count on. */
#define CALL_MICROPHONE 41
static jbyteArray host_bytes(JNIEnv *env, const uint8_t *bytes, size_t length) {
    if (length > (256u << 20)) return NULL;
    jbyteArray array = (*env)->NewByteArray(env, (jsize)length);
    if (array && length) (*env)->SetByteArrayRegion(env, array, 0, (jsize)length, (const jbyte *)bytes);
    return array;
}
/* One synchronous question to GalleryHost.call -> the answer's length (its bytes in the buffer of
 * jfgui_reply), or -1 (no host, null, an exception). */
int32_t jfgui_host_call(uint32_t kind, const uint8_t *bytes, size_t length) {
    JNIEnv *env = kind == CALL_MICROPHONE ? host_env_any_thread() : host_env();
    if (!env) return -1;
    jbyteArray in = host_bytes(env, bytes, length);
    if (!in) { (*env)->ExceptionClear(env); return -1; }
    jbyteArray out = (jbyteArray)(*env)->CallStaticObjectMethod(env, host_class, host_call, (jint)kind, in);
    (*env)->DeleteLocalRef(env, in);
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
        return -1;
    }
    if (!out) return -1;
    jsize n = (*env)->GetArrayLength(env, out);
    uintptr_t buffer = n >= 0 && n <= (jsize)(256u << 20) ? jfgui_reply((uint32_t)n) : 0;
    if (!buffer && n) { (*env)->DeleteLocalRef(env, out); return -1; }
    if (n) (*env)->GetByteArrayRegion(env, out, 0, n, (jbyte *)buffer);
    (*env)->DeleteLocalRef(env, out);
    if ((*env)->ExceptionCheck(env)) { (*env)->ExceptionClear(env); return -1; }
    return (int32_t)n;
}

/* The looper of the UI thread saw the wake-up's eventfd readable: empty it and ask for a frame (its tick
 * turns the wake-up into E_WAKE).  Nothing read: a tick took it already.  1 = keep watching. */
static int wake_ready(int fd, int events, void *data) {
    (void)data;
    uint64_t count;
    if (read(fd, &count, sizeof count) == (ssize_t)sizeof count && activity_class) {
        JNIEnv *env;
        if (java_vm && (*java_vm)->GetEnv(java_vm, (void **)&env, JNI_VERSION_1_6) == JNI_OK) {
            (*env)->CallStaticVoidMethod(env, activity_class, activity_frame);
            if ((*env)->ExceptionCheck(env)) (*env)->ExceptionClear(env);
        }
    }
    return (events & (ALOOPER_EVENT_ERROR | ALOOPER_EVENT_HANGUP)) ? 0 : 1;
}
/* once, on the UI thread after the start: its looper watches the wake-up */
static void wake_watch(void) {
    ALooper *looper = ALooper_forThread();
    int fd = jfgui_wake_fd();
    if (looper && fd >= 0) (void)ALooper_addFd(looper, fd, ALOOPER_POLL_CALLBACK, ALOOPER_EVENT_INPUT, wake_ready, NULL);
}

double jfgui_host_time_us(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) return 0;
    return (double)now.tv_sec * 1000000.0 + (double)now.tv_nsec / 1000.0;
}
static uint32_t time_ms(void) {
    uint64_t now = (uint64_t)jfgui_host_time_us() / 1000;
    if (!epoch_ms) epoch_ms = now;
    return (uint32_t)(now - epoch_ms);
}

/* order 1: R, G, B, A rows (the Bitmap's own order: copied row by row), else B, G, R, x */
void jfgui_host_present(const uint8_t *source, size_t length, int32_t width, int32_t height,
                         int32_t stride, const int32_t (*rects)[4], size_t count, uint32_t order) {
    if (!target_bitmap || !source || !rects || !count || count > 128
        || width <= 0 || height <= 0 || width > 4096 || height > 4096
        || stride < width * 4 || (size_t)stride * (size_t)height > length
        || target_info.width != (uint32_t)width || target_info.height != (uint32_t)height
        || target_info.stride < (uint32_t)width * 4) return;
    uint8_t *pixels = NULL;
    // Locking even an unchanged Bitmap changes its generation and triggers a GPU upload.
    // Only touch it when Rust reports damage, and only copy those rectangles.
    if (AndroidBitmap_lockPixels(target_env, target_bitmap, (void **)&pixels) != ANDROID_BITMAP_RESULT_SUCCESS) {
        presented = -3;
        return;
    }
    for (size_t i = 0; i < count; ++i) {
        int64_t right = (int64_t)rects[i][0] + rects[i][2];
        int64_t bottom = (int64_t)rects[i][1] + rects[i][3];
        int left = rects[i][0] < 0 ? 0 : rects[i][0];
        int top = rects[i][1] < 0 ? 0 : rects[i][1];
        int end_x = right > width ? width : (int)right;
        int end_y = bottom > height ? height : (int)bottom;
        if (end_x <= left || end_y <= top) continue;
        for (int y = top; y < end_y; ++y) {
            const uint8_t *s = source + (size_t)y * (size_t)stride + (size_t)left * 4;
            uint8_t *d = pixels + (size_t)y * target_info.stride + (size_t)left * 4;
            if (order == 1) {
                memcpy(d, s, (size_t)(end_x - left) * 4);
                continue;
            }
            for (int x = left; x < end_x; ++x) {
                d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = 255;
                d += 4; s += 4;
            }
        }
    }
    AndroidBitmap_unlockPixels(target_env, target_bitmap);
    presented = 1;
}
void jfgui_host_request(uint32_t kind, uint32_t id, const uint8_t *bytes, size_t length) {
    if (kind == 6 && bytes && length == 12) {
        int32_t height;
        memcpy(&height, bytes + 8, sizeof(height));
        ime_visible = height > 0;
    }
    /* the system's picker: 2 download (save a copy), 3 pick_file, 12 file_dialog; 34 the share
     * sheet, 35 the print dialog (GalleryPrint) */
    if (id && (kind == 2 || kind == 3 || kind == 12 || kind == 34 || kind == 35)) {
        JNIEnv *env = host_env();
        jbyteArray payload = env ? host_bytes(env, bytes, length) : NULL;
        if (payload) {
            jboolean taken = (*env)->CallStaticBooleanMethod(env, host_class, host_request, (jint)kind, (jint)id, payload);
            (*env)->DeleteLocalRef(env, payload);
            if ((*env)->ExceptionCheck(env)) { (*env)->ExceptionClear(env); taken = JNI_FALSE; }
            if (taken) return;
        } else if (env) {
            (*env)->ExceptionClear(env);
        }
    }
    /* Resolve every unsupported asynchronous service instead of leaving it pending. */
    if (id) (void)jfgui_complete(id, -3);
}

JNIEXPORT jint JNICALL Java_org_jflib_gallery_GalleryActivity_nativeRender(
        JNIEnv *env, jclass cls, jobject bitmap, jint dpi, jboolean new_surface) {
    (void)cls;
    if (AndroidBitmap_getInfo(env, bitmap, &target_info) != ANDROID_BITMAP_RESULT_SUCCESS
        || target_info.format != ANDROID_BITMAP_FORMAT_RGBA_8888
        || target_info.width == 0 || target_info.height == 0
        || target_info.width > 4096 || target_info.height > 4096) return -2;
    target_env = env;
    target_bitmap = bitmap;
    presented = 0;
    int result = 0;
    uint64_t frames = started ? jfgui_present_frames() : 0;
    if (!started) {
        (void)jfgui_buffer(0);
        result = jfgui_start((int32_t)target_info.width, (int32_t)target_info.height, dpi, 0);
        started = result == 0;
        if (started) wake_watch();
        if (started && a11y_wanted >= 0) (void)jfgui_a11y((uint32_t)a11y_wanted);
    } else {
        if (last_dpi != dpi) jfgui_event(9, 0, 0, 0, 0, 0, (uint32_t)dpi);
        if (new_surface || last_width != (int)target_info.width || last_height != (int)target_info.height)
            jfgui_event(8, 0, 0, 0, (int32_t)target_info.width, (int32_t)target_info.height, 0);
    }
    if (started) {
        last_width = (int)target_info.width;
        last_height = (int)target_info.height;
        last_dpi = dpi;
        jfgui_tick(time_ms());
        /* 2: a frame went through the GPU, the Bitmap rests (GalleryActivity draws nothing new) */
        if (!presented && jfgui_present_frames() != frames) presented = 2;
    }
    target_bitmap = NULL;
    target_env = NULL;
    return result != 0 ? -1 : presented;
}

/* (jfgui_PERF) microseconds spent presenting so far (lib/plat/web.rs) */
extern double jfgui_present_us(void);
JNIEXPORT jlong JNICALL Java_org_jflib_gallery_GalleryActivity_nativePresentUs(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return (jlong)jfgui_present_us();
}
/* the colour at the app's edge side (lib/plat/android_edges.rs): 0xFFRRGGBB, 0 = no frame yet */
extern uint32_t jfgui_edge(uint32_t side);
JNIEXPORT jint JNICALL Java_org_jflib_gallery_GalleryActivity_nativeEdge(JNIEnv *env, jclass cls, jint side) {
    (void)env; (void)cls;
    return started ? (jint)jfgui_edge((uint32_t)side) : 0;
}
JNIEXPORT jint JNICALL Java_org_jflib_gallery_GalleryActivity_nativeFrameDelay(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return started ? (jint)jfgui_frame_delay() : 250;
}
JNIEXPORT jbyteArray JNICALL Java_org_jflib_gallery_GalleryActivity_nativeEditorState(JNIEnv *env, jclass cls) {
    (void)cls;
    uint32_t length = jfgui_editor_snapshot();
    if (length > 262160) return NULL;
    jbyteArray out = (*env)->NewByteArray(env, (jsize)length);
    if (out) (*env)->SetByteArrayRegion(env, out, 0, (jsize)length, (const jbyte *)jfgui_editor_data());
    return out;
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeEditorReplace(
        JNIEnv *env, jclass cls, jint id, jbyteArray text, jint anchor, jint caret) {
    (void)cls;
    if (!started || !text) return;
    jsize length = (*env)->GetArrayLength(env, text);
    if (length < 0 || length > 262144) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer) return;
    (*env)->GetByteArrayRegion(env, text, 0, length, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return;
    if (jfgui_editor_replace((uint32_t)id, (uint32_t)length, (uint32_t)anchor, (uint32_t)caret))
        jfgui_input(time_ms());
}

JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeEvent(
        JNIEnv *env, jclass cls, jint type, jint button, jint mods, jint x, jint y, jint data) {
    (void)env; (void)cls;
    if (!started) return;
    jfgui_event((uint32_t)type, (uint32_t)button, (uint32_t)mods, 0, x, y, (uint32_t)data);
    jfgui_input(time_ms());
}
/* A raw finger (GalleryActivity.onTouchEvent -> lib/ui/touch.rs): phase 0 down, 1 move, 2 up, 3 cancel,
 * the pointer's id, px of the bitmap, time as SystemClock.uptimeMillis (CLOCK_MONOTONIC, as
 * jfgui_host_time_us).  The samples of one MotionEvent are handed over together (last). */
extern uint32_t jfgui_finger(uint32_t phase, uint32_t id, int32_t x, int32_t y, uint32_t age_ms);
extern uint32_t jfgui_touch_reached(void);
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeFinger(
        JNIEnv *env, jclass cls, jint phase, jint id, jint x, jint y, jlong time, jboolean last) {
    (void)env; (void)cls;
    if (!started) return;
    int64_t age = (int64_t)(jfgui_host_time_us() / 1000.0) - (int64_t)time;
    (void)jfgui_finger((uint32_t)phase, (uint32_t)id, x, y, age > 0 ? (uint32_t)age : 0);
    if (last) jfgui_input(time_ms());
}
/* One sample of a mouse or a pen (GalleryPointer.java; lib/plat/android_pointer.rs): px of the bitmap, the
 * rest as MotionEvent has it.  The samples of one event are handed over together (last). */
extern void jfgui_pointer(uint32_t phase, uint32_t tool, uint32_t buttons, uint32_t meta, int32_t x, int32_t y,
    float pressure, float tilt, float orientation);
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPointer_nativePointer(
        JNIEnv *env, jclass cls, jint phase, jint tool, jint buttons, jint meta, jint x, jint y,
        jfloat pressure, jfloat tilt, jfloat orientation, jboolean last) {
    (void)env; (void)cls;
    if (!started) return;
    jfgui_pointer((uint32_t)phase, (uint32_t)tool, (uint32_t)buttons, (uint32_t)meta, x, y, pressure, tilt, orientation);
    if (last) jfgui_input(time_ms());
}
/* A turn of the wheel (unit 0: notches) or of a touchpad's two fingers (1: px), up and right positive */
extern void jfgui_wheel(uint32_t unit, uint32_t meta, int32_t x, int32_t y, float dy, float dx);
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPointer_nativeWheel(
        JNIEnv *env, jclass cls, jint unit, jint meta, jint x, jint y, jfloat dy, jfloat dx) {
    (void)env; (void)cls;
    if (!started) return;
    jfgui_wheel((uint32_t)unit, (uint32_t)meta, x, y, dy, dx);
    jfgui_input(time_ms());
}
/* The captured pointer: the view holds it or not, its motion in the mouse's counts */
extern uint32_t jfgui_pointer_lock(uint32_t state);
extern uint32_t jfgui_motion(double dx, double dy);
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPointer_nativeCapture(JNIEnv *env, jclass cls, jboolean on) {
    (void)env; (void)cls;
    if (!started) return;
    jfgui_pointer_lock(on ? 1 : 0);
    jfgui_input(time_ms());
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPointer_nativeMotion(JNIEnv *env, jclass cls, jdouble dx, jdouble dy) {
    (void)env; (void)cls;
    if (started && jfgui_motion(dx, dy)) jfgui_input(time_ms());
}
/* Game pads (GalleryPads, lib/plat/android_pad.rs) */
extern void jfgui_pad_device(int32_t id, uint32_t vendor, uint32_t axes, uint32_t flags, const uint8_t *name, uintptr_t len);
extern uint32_t jfgui_pad_key(int32_t id, uint32_t code, uint32_t down);
extern void jfgui_pad_axes(int32_t id, const float *values);
extern void jfgui_pads_rest(void);
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPads_nativePad(
        JNIEnv *env, jclass cls, jint id, jint vendor, jint axes, jint flags, jbyteArray name) {
    (void)cls;
    jbyte text[400];
    jsize length = name ? (*env)->GetArrayLength(env, name) : 0;
    if (length > (jsize)sizeof text) length = sizeof text;
    if (length > 0) (*env)->GetByteArrayRegion(env, name, 0, length, text);
    jfgui_pad_device(id, (uint32_t)vendor, (uint32_t)axes, (uint32_t)flags, (const uint8_t *)text, (uintptr_t)length);
}
JNIEXPORT jboolean JNICALL Java_org_jflib_gallery_GalleryPads_nativePadKey(JNIEnv *env, jclass cls, jint id, jint code, jboolean down) {
    (void)env; (void)cls;
    return jfgui_pad_key(id, (uint32_t)code, down) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPads_nativePadAxes(JNIEnv *env, jclass cls, jint id, jfloatArray values) {
    (void)cls;
    float v[12] = {0}; /* APAD_AXES */
    if (!values || (*env)->GetArrayLength(env, values) != 12) return;
    (*env)->GetFloatArrayRegion(env, values, 0, 12, v);
    jfgui_pad_axes(id, v);
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPads_nativePadsRest(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    jfgui_pads_rest();
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryPads_nativePadInput(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    if (started) jfgui_input(time_ms());
}
JNIEXPORT jboolean JNICALL Java_org_jflib_gallery_GalleryActivity_nativeFingerReached(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return started && jfgui_touch_reached();
}
/* "NAME=value" into the app's environment before it starts (LANGUAGE: the system's locales). */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeEnv(
        JNIEnv *env, jclass cls, jbyteArray entry) {
    (void)cls;
    if (started || !entry) return;
    jsize length = (*env)->GetArrayLength(env, entry);
    if (length <= 0 || length > 4096) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer) return;
    (*env)->GetByteArrayRegion(env, entry, 0, length, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return;
    jfgui_env((uint32_t)length);
}

/* The displays (GalleryActivity.screens, lib/plat/web_screen.rs): one line each; before the
 * start and after every change (E_SETTINGS with SET_MONITORS then). */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeScreens(
        JNIEnv *env, jclass cls, jbyteArray lines) {
    (void)cls;
    if (!lines) return;
    jsize length = (*env)->GetArrayLength(env, lines);
    if (length <= 0 || length > 65536) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer) return;
    (*env)->GetByteArrayRegion(env, lines, 0, length, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return;
    jfgui_screens((uint32_t)length);
    if (started) jfgui_input(time_ms());
}

JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeText(
        JNIEnv *env, jclass cls, jbyteArray text) {
    (void)cls;
    if (!started || !text) return;
    jsize length = (*env)->GetArrayLength(env, text);
    if (length <= 0 || length > 262144) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer) return;
    (*env)->GetByteArrayRegion(env, text, 0, length, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return;
    jfgui_text((uint32_t)length);
    jfgui_input(time_ms());
}
/* A key of a keyboard and the text it writes (GalleryKeys.key; lib/plat/android_keys.rs): one input, the
 * key before its text as on the other platforms. */
extern uint32_t jfgui_key(uint32_t flags, uint32_t code, uint32_t scan, uint32_t meta, uint32_t shown, uint32_t base);
JNIEXPORT jboolean JNICALL Java_org_jflib_gallery_GalleryKeys_nativeKey(
        JNIEnv *env, jclass cls, jint flags, jint code, jint scan, jint meta, jint shown, jint base, jbyteArray text) {
    (void)cls;
    if (!started) return JNI_FALSE;
    uint32_t has = jfgui_key((uint32_t)flags, (uint32_t)code, (uint32_t)scan, (uint32_t)meta, (uint32_t)shown, (uint32_t)base);
    jsize length = text ? (*env)->GetArrayLength(env, text) : 0;
    uintptr_t buffer = length > 0 && length <= 64 ? jfgui_buffer((uint32_t)length) : 0;
    if (buffer) {
        (*env)->GetByteArrayRegion(env, text, 0, length, (jbyte *)buffer);
        jfgui_text((uint32_t)length);
    }
    if (has || buffer) jfgui_input(time_ms());
    return has ? JNI_TRUE : JNI_FALSE;
}
/* The keyboard's composition while a field the app draws itself has it (GalleryInputConnection,
 * no text box published): the field's preedit, the caret a byte offset (lib/plat/android_ime.rs). */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativePreedit(
        JNIEnv *env, jclass cls, jbyteArray text, jint caret) {
    (void)cls;
    if (!started || !text) return;
    jsize length = (*env)->GetArrayLength(env, text);
    if (length < 0 || length > 16384 || caret < 0 || caret > length) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer) return;
    if (length) (*env)->GetByteArrayRegion(env, text, 0, length, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return;
    jfgui_preedit((uint32_t)length, (uint32_t)caret);
    jfgui_input(time_ms());
}
/* The accessibility tree (GalleryAccessibility.java, lib/plat/web_a11y.rs): the mirror on or
 * off, the updates since the last call (each: u32 length + update), an action for a node. */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeA11y(JNIEnv *env, jclass cls, jboolean on) {
    (void)env; (void)cls;
    a11y_wanted = on ? 2 : 0; /* 2: the rich format (a11y_wire VERSION2) */
    if (!started) return;
    (void)jfgui_a11y((uint32_t)a11y_wanted);
    jfgui_input(time_ms());
}
JNIEXPORT jbyteArray JNICALL Java_org_jflib_gallery_GalleryActivity_nativeA11yTake(JNIEnv *env, jclass cls) {
    (void)cls;
    if (!started) return NULL;
    uint32_t length = jfgui_a11y_take();
    if (length == 0 || length > (64u << 20)) return NULL;
    jbyteArray out = (*env)->NewByteArray(env, (jsize)length);
    if (out) (*env)->SetByteArrayRegion(env, out, 0, (jsize)length, (const jbyte *)jfgui_a11y_data());
    return out;
}
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryActivity_nativeA11yAct(
        JNIEnv *env, jclass cls, jint win, jint key_lo, jint key_hi, jint act, jint a, jint b, jdouble value,
        jbyteArray text) {
    (void)cls;
    if (!started) return;
    jsize length = text ? (*env)->GetArrayLength(env, text) : 0;
    if (length < 0 || length > 262144) return;
    uintptr_t buffer = jfgui_buffer((uint32_t)length);
    if (!buffer && length) return;
    if (length) {
        (*env)->GetByteArrayRegion(env, text, 0, length, (jbyte *)buffer);
        if ((*env)->ExceptionCheck(env)) return;
    }
    if (jfgui_a11y_act((uint32_t)win, (uint32_t)key_lo, (uint32_t)key_hi, (uint32_t)act, a, b, value, (uint32_t)length))
        jfgui_input(time_ms());
}
/* The answer of the picker (GalleryHost): status as jfgui_complete (2 done, -4 cancelled ...);
 * uri: the chosen content:// document (file_dialog, pick_file), null for download's export. */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryHost_nativeResult(
        JNIEnv *env, jclass cls, jint id, jint status, jbyteArray uri) {
    (void)cls;
    if (!started) return;
    jsize length = uri ? (*env)->GetArrayLength(env, uri) : 0;
    if (uri && length >= 0 && length <= 65536) {
        uintptr_t buffer = jfgui_buffer((uint32_t)length);
        if (buffer || !length) {
            if (length) (*env)->GetByteArrayRegion(env, uri, 0, length, (jbyte *)buffer);
            if (!(*env)->ExceptionCheck(env)) (void)jfgui_file_result((uint32_t)id, status, (uint32_t)length);
        }
    } else {
        (void)jfgui_complete((uint32_t)id, status);
    }
    jfgui_input(time_ms());
}
/* A provider whose tree the app listed reported a change (GalleryHost's ContentObserver): the
 * name cache of content:// starts again.  Any thread; only a counter. */
JNIEXPORT void JNICALL Java_org_jflib_gallery_GalleryHost_nativeChanged(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    jfgui_content_changed();
}
/* The SurfaceView's surface (GalleryActivity, lib/plat/android_gpu.rs), null when it went: Rust gives
 * up its swapchain before this returns; this file holds one reference while Rust knows the window.
 * -> a frame waits to go to the Bitmap. */
static ANativeWindow *gpu_window;
JNIEXPORT jboolean JNICALL Java_org_jflib_gallery_GalleryActivity_nativeGpuSurface(
        JNIEnv *env, jclass cls, jobject surface) {
    (void)cls;
    ANativeWindow *window = surface ? ANativeWindow_fromSurface(env, surface) : NULL;
    if (window == gpu_window) {
        if (window) ANativeWindow_release(window);
        return JNI_FALSE;
    }
    uint32_t waits = gpu_window ? jfgui_gpu_surface(0) : 0;
    if (gpu_window) ANativeWindow_release(gpu_window);
    gpu_window = window;
    if (window) (void)jfgui_gpu_surface((uintptr_t)window);
    return waits ? JNI_TRUE : JNI_FALSE;
}
/* (tests) the GPU output's counters; op 1 loses the device, 2 settles, 3 asks for a full frame
 * (GalleryGpuInstrumentation) */
JNIEXPORT jbyteArray JNICALL Java_org_jflib_gallery_GalleryActivity_nativeGpuTest(JNIEnv *env, jclass cls, jint op) {
    (void)cls;
    if (!started) return NULL;
    uint32_t length = jfgui_gpu_test((uint32_t)op);
    jbyteArray out = (*env)->NewByteArray(env, (jsize)length);
    if (out && length) (*env)->SetByteArrayRegion(env, out, 0, (jsize)length, (const jbyte *)jfgui_response());
    return out;
}
JNIEXPORT jboolean JNICALL Java_org_jflib_gallery_GalleryActivity_nativeIme(
        JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return ime_visible ? JNI_TRUE : JNI_FALSE;
}
