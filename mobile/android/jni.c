// Joins Core.java to the Rust core (mobile/core/tansu.h). Text crosses as
// UTF-8 bytes: Java's own string functions use a variant Rust can't read.

#include <jni.h>
#include <stdlib.h>
#include <string.h>

#include "tansu.h"

static TansuPhone *phone;

/// A zero-terminated copy; free() it.
static char *text(JNIEnv *env, jbyteArray bytes) {
  jsize n = (*env)->GetArrayLength(env, bytes);
  char *out = malloc((size_t)n + 1);
  if (!out) return NULL;
  (*env)->GetByteArrayRegion(env, bytes, 0, n, (jbyte *)out);
  out[n] = 0;
  return out;
}

static jbyteArray give(JNIEnv *env, const void *data, size_t len) {
  jbyteArray out = (*env)->NewByteArray(env, (jsize)len);
  if (out) (*env)->SetByteArrayRegion(env, out, 0, (jsize)len, data);
  return out;
}

static jbyteArray give_text(JNIEnv *env, char *s) {
  if (!s) return NULL;
  jbyteArray out = give(env, s, strlen(s));
  tansu_free_text(s);
  return out;
}

JNIEXPORT jboolean JNICALL Java_dev_tansu_notebook_Core_start(JNIEnv *env, jclass c,
                                                              jbyteArray data, jbyteArray vault) {
  char *d = text(env, data), *v = text(env, vault);
  phone = tansu_start(d, v);
  free(d);
  free(v);
  return phone != NULL;
}

JNIEXPORT jbyteArray JNICALL Java_dev_tansu_notebook_Core_call(JNIEnv *env, jclass c,
                                                               jbyteArray cmd, jbyteArray args) {
  char *n = text(env, cmd), *a = text(env, args);
  char *answer = tansu_call(phone, n, a);
  free(n);
  free(a);
  return give_text(env, answer);
}

JNIEXPORT jbyteArray JNICALL Java_dev_tansu_notebook_Core_path(JNIEnv *env, jclass c,
                                                               jbyteArray rel) {
  char *r = text(env, rel);
  char *path = tansu_path(phone, r);
  free(r);
  return give_text(env, path);
}

/// { bytes, mime, policy } or null.
JNIEXPORT jobjectArray JNICALL Java_dev_tansu_notebook_Core_file(JNIEnv *env, jclass c,
                                                                 jbyteArray path) {
  char *p = text(env, path);
  TansuFile file = {0};
  bool found = tansu_file(phone, p, &file);
  free(p);
  if (!found) return NULL;
  jobjectArray out = (*env)->NewObjectArray(env, 3, (*env)->FindClass(env, "[B"), NULL);
  if (out) {
    (*env)->SetObjectArrayElement(env, out, 0, give(env, file.data, file.len));
    (*env)->SetObjectArrayElement(env, out, 1, give(env, file.mime, strlen(file.mime)));
    (*env)->SetObjectArrayElement(env, out, 2, give(env, file.policy, strlen(file.policy)));
  }
  tansu_free_file(&file);
  return out;
}
