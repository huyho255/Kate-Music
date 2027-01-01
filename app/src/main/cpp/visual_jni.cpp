#include <jni.h>
#include <cstdint>

extern "C" void kate_spectrum(const float*, uint32_t, float*);
extern "C" void kate_blur(uint32_t*, size_t, size_t, size_t);

extern "C" JNIEXPORT void JNICALL
Java_com_mochyy_mochymusic_VisualNative_spectrum(JNIEnv* env, jobject, jfloatArray samples, jint rate, jfloatArray bands) {
    if (rate <= 0 || env->GetArrayLength(samples) != 2048 || env->GetArrayLength(bands) != 40) return;
    float input[2048], output[40];
    env->GetFloatArrayRegion(samples, 0, 2048, input);
    kate_spectrum(input, rate, output);
    env->SetFloatArrayRegion(bands, 0, 40, output);
}

extern "C" JNIEXPORT void JNICALL
Java_com_mochyy_mochymusic_VisualNative_blur(JNIEnv* env, jobject, jintArray pixels, jint w, jint h, jint radius) {
    if (w <= 0 || h <= 0 || radius < 0 || radius > 1024 ||
        int64_t(w) * h != env->GetArrayLength(pixels)) return;
    auto data = env->GetIntArrayElements(pixels, nullptr);
    if (!data) return;
    kate_blur(reinterpret_cast<uint32_t*>(data), w, h, radius);
    env->ReleaseIntArrayElements(pixels, data, 0);
}
