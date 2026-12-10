/*
 * JNI & NativeActivity forwarding bridge from Volt Plus (`dev.horizon.android.RustActivity`)
 * to the bundled prebuilt `rust` engine (`libsunrise_android.so`).
 */
#include <jni.h>
#include <stddef.h>

extern void starling_on_create(void *activity, void *saved, size_t saved_size);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_StarlingActivity_onStorage(
    JNIEnv *env, jclass cls, jstring folder);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_StarlingActivity_nativeDocumentResult(
    JNIEnv *env, jobject activity, jint request, jint result, jstring uri);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_StarlingActivity_onImeHeight(
    JNIEnv *env, jclass cls, jint pixels);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_StarlingActivity_onSafeInsets(
    JNIEnv *env, jclass cls, jint left, jint top, jint right, jint bottom);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_StarlingActivity_onPointerCaptureLost(
    JNIEnv *env, jclass cls);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_TextMirror_onMirrorEdit(
    JNIEnv *env, jclass cls, jstring text, jint cursor, jint anchor, jint generation);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_TextMirror_onMirrorAction(
    JNIEnv *env, jclass cls);

extern JNIEXPORT void JNICALL
Java_io_github_juanluci_starling_TextMirror_onMirrorKey(
    JNIEnv *env, jclass cls, jint code);

extern JNIEXPORT jstring JNICALL
Java_io_github_juanluci_starling_DiagnosticsActivity_makeReport(
    JNIEnv *env, jobject activity, jstring private_folder, jstring game_folder, jboolean export_zip);

__attribute__((visibility("default")))
void rust_on_create(void *activity, void *saved, size_t saved_size) {
    starling_on_create(activity, saved, saved_size);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_onStorage(
    JNIEnv *env, jclass cls, jstring folder) {
    Java_io_github_juanluci_starling_StarlingActivity_onStorage(env, cls, folder);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_nativeDocumentResult(
    JNIEnv *env, jobject activity, jint request, jint result, jstring uri) {
    Java_io_github_juanluci_starling_StarlingActivity_nativeDocumentResult(
        env, activity, request, result, uri);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_onImeHeight(
    JNIEnv *env, jclass cls, jint pixels) {
    Java_io_github_juanluci_starling_StarlingActivity_onImeHeight(env, cls, pixels);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_onSafeInsets(
    JNIEnv *env, jclass cls, jint left, jint top, jint right, jint bottom) {
    Java_io_github_juanluci_starling_StarlingActivity_onSafeInsets(
        env, cls, left, top, right, bottom);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_onPointerCaptureLost(
    JNIEnv *env, jclass cls) {
    Java_io_github_juanluci_starling_StarlingActivity_onPointerCaptureLost(env, cls);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorEdit(
    JNIEnv *env, jclass cls, jstring text, jint cursor, jint anchor, jint generation) {
    Java_io_github_juanluci_starling_TextMirror_onMirrorEdit(
        env, cls, text, cursor, anchor, generation);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorAction(
    JNIEnv *env, jclass cls) {
    Java_io_github_juanluci_starling_TextMirror_onMirrorAction(env, cls);
}

JNIEXPORT void JNICALL
Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorKey(
    JNIEnv *env, jclass cls, jint code) {
    Java_io_github_juanluci_starling_TextMirror_onMirrorKey(env, cls, code);
}

JNIEXPORT jstring JNICALL
Java_dev_horizon_android_RustActivity_makeReport(
    JNIEnv *env, jobject activity, jstring private_folder, jstring game_folder, jboolean export_zip) {
    return Java_io_github_juanluci_starling_DiagnosticsActivity_makeReport(
        env, activity, private_folder, game_folder, export_zip);
}
