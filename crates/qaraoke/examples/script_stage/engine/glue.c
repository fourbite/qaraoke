// What stands between the closed box and QuickJS: run a script, call its `hear` with JSON, and give back JSON.
// The host shares nothing with it but the memory. `build.sh` turns it and QuickJS into `quickjs.wasm`.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>

#include "quickjs.h"

#define EXPORT(name) __attribute__((export_name(name)))

// The first byte of every answer.
enum { NOTHING = 0, PICTURE = 1, THROWN = 2 };

#define SCRIPT_MEMORY (32 * 1024 * 1024)
#define SCRIPT_STACK (256 * 1024)

static JSRuntime *runtime;
static JSContext *context;
static uint8_t *answer;
// The host writes a 1 here when the answer took too long.
static volatile int32_t late;

// Without these the engine would ask the system for the time and for random bytes. There is no system here.
int gettimeofday(struct timeval *restrict time, void *restrict zone) {
    (void)zone;
    memset(time, 0, sizeof *time);
    return 0;
}

int clock_gettime(clockid_t clock, struct timespec *time) {
    (void)clock;
    memset(time, 0, sizeof *time);
    return 0;
}

int getentropy(void *bytes, size_t length) {
    memset(bytes, 7, length);
    return 0;
}

// What prints does nothing, so that no part of the system for files is needed. The names are those of musl.
size_t __stdio_write(FILE *file, const unsigned char *bytes, size_t length) {
    (void)file;
    (void)bytes;
    return length;
}

size_t __stdout_write(FILE *file, const unsigned char *bytes, size_t length) {
    return __stdio_write(file, bytes, length);
}

off_t __stdio_seek(FILE *file, off_t place, int from) {
    (void)file;
    (void)place;
    (void)from;
    return -1;
}

int __stdio_close(FILE *file) {
    (void)file;
    return 0;
}

int __clock_nanosleep(clockid_t clock, int flags, const struct timespec *wanted, struct timespec *left) {
    (void)clock;
    (void)flags;
    (void)wanted;
    (void)left;
    return 0;
}

static int is_late(JSContext *of, void *data) {
    (void)of;
    (void)data;
    return late != 0;
}

EXPORT("late") int32_t place_of_late(void) { return (int32_t)&late; }

EXPORT("space") void *space(size_t length) { return malloc(length); }

static uint64_t give(uint8_t kind, const char *text, size_t length) {
    free(answer);
    answer = malloc(length + 1);
    if (!answer)
        abort();
    answer[0] = kind;
    if (length)
        memcpy(answer + 1, text, length);
    return (uint64_t)(uintptr_t)answer << 32 | (uint32_t)(length + 1);
}

static uint64_t give_value(uint8_t kind, JSValue value) {
    size_t length;
    const char *text = JS_ToCStringLen(context, &length, value);
    uint64_t place = text ? give(kind, text, length) : give(THROWN, "", 0);
    JS_FreeCString(context, text);
    JS_FreeValue(context, value);
    return place;
}

static uint64_t give_exception(void) { return give_value(THROWN, JS_GetException(context)); }

EXPORT("open") int32_t open_engine(void) {
    runtime = JS_NewRuntime();
    if (!runtime)
        return 0;
    JS_SetMemoryLimit(runtime, SCRIPT_MEMORY);
    JS_SetMaxStackSize(runtime, SCRIPT_STACK);
    JS_SetInterruptHandler(runtime, is_late, NULL);
    context = JS_NewContextRaw(runtime);
    // Everything but `Date`, `performance`, `WeakRef` and what a browser adds. The same list is in `in_app.rs`.
    return context && !JS_AddIntrinsicBaseObjects(context) && !JS_AddIntrinsicEval(context) &&
           (JS_AddIntrinsicRegExpCompiler(context), !JS_AddIntrinsicRegExp(context)) &&
           !JS_AddIntrinsicJSON(context) && !JS_AddIntrinsicProxy(context) && !JS_AddIntrinsicMapSet(context) &&
           !JS_AddIntrinsicTypedArrays(context) && !JS_AddIntrinsicPromise(context);
}

// Takes the text, which ends with a zero, and frees it.
EXPORT("run") uint64_t run(char *script, size_t length) {
    JSValue result = JS_Eval(context, script, length, "script", JS_EVAL_TYPE_GLOBAL);
    free(script);
    if (JS_IsException(result))
        return give_exception();
    JS_FreeValue(context, result);
    return give(NOTHING, "", 0);
}

EXPORT("hear") uint64_t hear(char *event, size_t length) {
    JSValue heard = JS_ParseJSON(context, event, length, "event");
    free(event);
    if (JS_IsException(heard))
        return give_exception();
    JSValue global = JS_GetGlobalObject(context);
    JSValue function = JS_GetPropertyStr(context, global, "hear");
    JSValue result = JS_Call(context, function, global, 1, &heard);
    JS_FreeValue(context, function);
    JS_FreeValue(context, global);
    JS_FreeValue(context, heard);
    if (JS_IsException(result))
        return give_exception();
    if (JS_IsUndefined(result))
        return give(NOTHING, "", 0);
    JSValue text = JS_JSONStringify(context, result, JS_UNDEFINED, JS_UNDEFINED);
    JS_FreeValue(context, result);
    return JS_IsException(text) ? give_exception() : give_value(PICTURE, text);
}
