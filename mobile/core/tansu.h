// The Rust core as seen from the native shells. The code is in
// src-tauri/src/ffi.rs; the two must match.
//
// Every function may be called from any thread. Text is UTF-8.
#ifndef TANSU_H
#define TANSU_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct TansuPhone TansuPhone;

typedef struct {
  uint8_t *data;
  size_t len;
  char *mime;
  char *policy;  // Content-Security-Policy
} TansuFile;

// `data`: settings and caches. `vault`: the notes. NULL if they can't be used.
// The result lives as long as the app.
TansuPhone *tansu_start(const char *data, const char *vault);

// Runs a command with JSON arguments. Free the answer with tansu_free_text.
char *tansu_call(const TansuPhone *phone, const char *cmd, const char *args);

// A page of the app or `vault/<file>`; false if there is none. The path is
// percent-decoded, without a leading slash. Free it with tansu_free_file.
bool tansu_file(const TansuPhone *phone, const char *path, TansuFile *out);

// Where a vault file is on the device, or NULL. Free with tansu_free_text.
char *tansu_path(const TansuPhone *phone, const char *rel);

void tansu_free_text(char *text);
void tansu_free_file(TansuFile *file);

#endif
