// What stands between the closed box and QuickJS: run a script, call its `hear` with JSON, and give back what it answers.
// The host shares nothing with it but the memory. `build.sh` turns it and QuickJS into `quickjs.wasm`.
#include <stdbool.h>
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
#define LONGEST_STACK (16 * 1024)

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

// Makes a new answer of this kind, with room for so much more.
static uint64_t make_answer(uint8_t kind, size_t length) {
    free(answer);
    answer = malloc(length + 1);
    if (!answer)
        abort();
    answer[0] = kind;
    return (uint64_t)(uintptr_t)answer << 32 | (uint32_t)(length + 1);
}

// Without memory for a text there is none, and its length is 0.
static const char *text_of(JSValueConst value, size_t *length) {
    *length = 0;
    const char *text = JS_ToCStringLen(context, length, value);
    if (!text)
        JS_FreeValue(context, JS_GetException(context));
    return text;
}

// What was thrown as a text, and after a zero where that was, when it is an error that knows it.
static uint64_t give_exception(void) {
    JSValue error = JS_GetException(context);
    size_t length, more = 0;
    const char *text = text_of(error, &length);
    JSValue place = JS_IsError(error) ? JS_GetPropertyStr(context, error, "stack") : JS_UNDEFINED;
    const char *stack = JS_IsString(place) ? text_of(place, &more) : NULL;
    // A script can write anything there.
    if (more > LONGEST_STACK)
        more = 0;
    uint64_t given = make_answer(THROWN, length + 1 + more);
    if (length)
        memcpy(answer + 1, text, length);
    answer[1 + length] = 0;
    if (more)
        memcpy(answer + 2 + length, stack, more);
    JS_FreeCString(context, stack);
    JS_FreeCString(context, text);
    JS_FreeValue(context, place);
    JS_FreeValue(context, error);
    return given;
}

EXPORT("open") int32_t open_engine(void) {
    runtime = JS_NewRuntime();
    if (!runtime)
        return 0;
    JS_SetMemoryLimit(runtime, SCRIPT_MEMORY);
    JS_SetMaxStackSize(runtime, SCRIPT_STACK);
    JS_SetInterruptHandler(runtime, is_late, NULL);
    context = JS_NewContextRaw(runtime);
    // Everything but `Date`, `performance`, `WeakRef` and what a browser adds.
    return context && !JS_AddIntrinsicBaseObjects(context) && !JS_AddIntrinsicEval(context) &&
           (JS_AddIntrinsicRegExpCompiler(context), !JS_AddIntrinsicRegExp(context)) &&
           !JS_AddIntrinsicJSON(context) && !JS_AddIntrinsicProxy(context) && !JS_AddIntrinsicMapSet(context) &&
           !JS_AddIntrinsicTypedArrays(context) && !JS_AddIntrinsicPromise(context);
}

// The answer goes over as values and not as JSON. Most of it is numbers, and it takes the engine long to write one as a
// text here. `values.rs` reads this.
enum { NONE, FALSE, TRUE, NUMBER, TEXT, LIST, OBJECT, END };

#define LONGEST (256 * 1024)
#define DEEPEST 32

static size_t room, used;

static bool add(const void *bytes, size_t length) {
    if (length > LONGEST - used) {
        JS_ThrowRangeError(context, "the answer is too long");
        return false;
    }
    if (used + length > room) {
        size_t more = (used + length) * 2;
        uint8_t *larger = realloc(answer, more);
        if (!larger)
            abort();
        answer = larger;
        room = more;
    }
    memcpy(answer + used, bytes, length);
    used += length;
    return true;
}

static bool add_byte(uint8_t byte) { return add(&byte, 1); }

static bool add_text(JSValueConst value) {
    size_t length;
    const char *text = JS_ToCStringLen(context, &length, value);
    if (!text)
        return false;
    uint32_t count = length;
    bool is_done = add_byte(TEXT) && add(&count, 4) && add(text, length);
    JS_FreeCString(context, text);
    return is_done;
}

static bool add_value(JSValueConst value, int depth);

// Takes the value.
static bool add_part(JSValue value, int depth) {
    if (JS_IsException(value))
        return false;
    bool is_done = add_value(value, depth + 1);
    JS_FreeValue(context, value);
    return is_done;
}

static bool add_list(JSValueConst list, int depth) {
    int64_t length;
    if (JS_GetLength(context, list, &length) || !add_byte(LIST))
        return false;
    for (int64_t at = 0; at < length; at++)
        if (!add_part(JS_GetPropertyInt64(context, list, at), depth))
            return false;
    return add_byte(END);
}

static bool add_object(JSValueConst object, int depth) {
    JSPropertyEnum *names;
    uint32_t count;
    if (!add_byte(OBJECT) ||
        JS_GetOwnPropertyNames(context, &names, &count, object, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY))
        return false;
    bool is_done = true;
    for (uint32_t at = 0; at < count && is_done; at++) {
        JSValue value = JS_GetProperty(context, object, names[at].atom);
        if (JS_IsUndefined(value))
            continue;
        JSValue name = JS_AtomToString(context, names[at].atom);
        is_done = !JS_IsException(name) && add_text(name);
        JS_FreeValue(context, name);
        if (is_done)
            is_done = add_part(value, depth);
        else
            JS_FreeValue(context, value);
    }
    JS_FreePropertyEnum(context, names, count);
    return is_done && add_byte(END);
}

static bool add_value(JSValueConst value, int depth) {
    if (depth > DEEPEST) {
        JS_ThrowRangeError(context, "the answer is too deep");
        return false;
    }
    if (JS_IsNumber(value)) {
        double number;
        return !JS_ToFloat64(context, &number, value) && add_byte(NUMBER) && add(&number, 8);
    }
    if (JS_IsString(value))
        return add_text(value);
    if (JS_IsBool(value))
        return add_byte(JS_VALUE_GET_BOOL(value) ? TRUE : FALSE);
    if (JS_IsArray(value))
        return add_list(value, depth);
    if (JS_IsObject(value) && !JS_IsFunction(context, value))
        return add_object(value, depth);
    return add_byte(NONE);
}

static uint64_t place_of(size_t length) { return (uint64_t)(uintptr_t)answer << 32 | (uint32_t)length; }

// Takes the text, which ends with a zero, and frees it.
EXPORT("run") uint64_t run(char *script, size_t length) {
    JSValue result = JS_Eval(context, script, length, "script", JS_EVAL_TYPE_GLOBAL);
    free(script);
    if (JS_IsException(result))
        return give_exception();
    JS_FreeValue(context, result);
    return make_answer(NOTHING, 0);
}

EXPORT("hear") uint64_t hear(char *event, size_t length) {
    JSValue heard = JS_ParseJSON(context, event, length, "event");
    free(event);
    if (JS_IsException(heard))
        return give_exception();
    // By its name, because a `const` or a `let` is no part of the global object.
    static const char name[] = "typeof hear === 'function' ? hear : null";
    JSValue function = JS_Eval(context, name, sizeof name - 1, "name", JS_EVAL_TYPE_GLOBAL);
    if (JS_IsException(function)) {
        JS_FreeValue(context, heard);
        return give_exception();
    }
    JSValue result = JS_IsNull(function) ? JS_ThrowTypeError(context, "there is no function called hear")
                                         : JS_Call(context, function, JS_UNDEFINED, 1, &heard);
    JS_FreeValue(context, function);
    JS_FreeValue(context, heard);
    if (JS_IsException(result))
        return give_exception();
    if (JS_IsPromise(result)) {
        JS_FreeValue(context, result);
        JS_ThrowTypeError(context, "hear gives a promise. Write it without async");
        return give_exception();
    }
    if (JS_IsUndefined(result) || JS_IsNull(result))
        return make_answer(NOTHING, 0);
    free(answer);
    answer = NULL;
    room = used = 0;
    add_byte(PICTURE);
    bool is_done = add_value(result, 0);
    JS_FreeValue(context, result);
    return is_done ? place_of(used) : give_exception();
}
