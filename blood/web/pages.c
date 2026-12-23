#include <stddef.h>
#include <stdint.h>
#include <string.h>
#ifdef __GLIBC__
#include <malloc.h>

/* A reply is copied into a buffer of its own, and a big snapshot's (128 KiB and up) was mapped and
   given back to the system for each request: keep up to 1 MiB for the next one. glibc gives each
   thread an arena of its own, and that's left so: with one for all of them, the server's threads
   waited on each other for these buffers and answered half as many requests. */
__attribute__((constructor)) static void keep_buffers(void) {
    mallopt(M_MMAP_THRESHOLD, 1 << 20);
    mallopt(M_TRIM_THRESHOLD, 1 << 20);
}
#endif

static const uint8_t f0[] = {
#embed "../../web/src/page/index.html"
};
static const uint8_t f1[] = {
#embed "../../web/src/page/app.css"
};
static const uint8_t f2[] = {
#embed "../../web/src/page/rows.css"
};
static const uint8_t f3[] = {
#embed "../../web/src/page/cards.css"
};
static const uint8_t f4[] = {
#embed "../../web/src/page/mission.css"
};
static const uint8_t f5[] = {
#embed "../../web/src/page/panels.css"
};
static const uint8_t f6[] = {
#embed "../../web/src/page/agents.css"
};
static const uint8_t f7[] = {
#embed "../../web/src/page/themes.css"
};
static const uint8_t f8[] = {
#embed "../../web/src/page/themes.js"
};
static const uint8_t f9[] = {
#embed "../../web/src/page/base.js"
};
static const uint8_t f10[] = {
#embed "../../web/src/page/width.js"
};
static const uint8_t f11[] = {
#embed "../../web/src/page/bars.js"
};
static const uint8_t f12[] = {
#embed "../../web/src/page/lanes.js"
};
static const uint8_t f13[] = {
#embed "../../web/src/page/sections.js"
};
static const uint8_t f14[] = {
#embed "../../web/src/page/side.js"
};
static const uint8_t f15[] = {
#embed "../../web/src/page/agents.js"
};
static const uint8_t f16[] = {
#embed "../../web/src/page/subcard.js"
};
static const uint8_t f17[] = {
#embed "../../web/src/page/order.js"
};
static const uint8_t f18[] = {
#embed "../../web/src/page/chat.js"
};
static const uint8_t f19[] = {
#embed "../../web/src/page/news.js"
};
static const uint8_t f20[] = {
#embed "../../web/src/page/head.js"
};
static const uint8_t f21[] = {
#embed "../../web/src/page/strip.js"
};
static const uint8_t f22[] = {
#embed "../../web/src/page/stream.js"
};
static const uint8_t f23[] = {
#embed "../../web/src/page/act.js"
};
static const uint8_t f24[] = {
#embed "../../web/src/page/confirm.js"
};
static const uint8_t f25[] = {
#embed "../../web/src/page/handoff.js"
};
static const uint8_t f26[] = {
#embed "../../web/src/page/drawers.js"
};
static const uint8_t f27[] = {
#embed "../../web/src/page/tour.js"
};
static const uint8_t f28[] = {
#embed "../../web/src/page/sends.js"
};
static const uint8_t f29[] = {
#embed "../../web/src/page/steer.js"
};
static const uint8_t f30[] = {
#embed "../../web/src/page/cards.js"
};
static const uint8_t f31[] = {
#embed "../../web/src/page/composer.js"
};
static const uint8_t f32[] = {
#embed "../../web/src/page/suggest.js"
};
static const uint8_t f33[] = {
#embed "../../web/src/page/working.js"
};
static const uint8_t f34[] = {
#embed "../../web/src/page/term.js"
};
static const uint8_t f35[] = {
#embed "../../web/src/page/inbox.js"
};
static const uint8_t f36[] = {
#embed "../../web/src/page/chief.js"
};
static const uint8_t f37[] = {
#embed "../../web/src/page/mission.js"
};
static const uint8_t f38[] = {
#embed "../../web/src/page/tabs.js"
};
static const uint8_t f39[] = {
#embed "../../web/src/page/panels.js"
};
static const uint8_t f40[] = {
#embed "../../web/src/page/jump.js"
};
static const uint8_t f41[] = {
#embed "../../web/src/page/keys.js"
};
static const uint8_t f42[] = {
#embed "../../web/src/page/update.js"
};
static const uint8_t f43[] = {
#embed "../../web/src/page/app.js"
};
static const uint8_t f44[] = {
#embed "../../web/src/page/favicon.svg"
};
static const uint8_t f45[] = {
#embed "../../web/src/page/favicon-32.png"
};
static const uint8_t f46[] = {
#embed "../../web/src/page/favicon.ico"
};
static const uint8_t f47[] = {
#embed "../../web/src/page/apple-touch-icon.png"
};

static const uint8_t *const data[] = {
    f0, f1, f2, f3, f4, f5, f6, f7, f8, f9, f10, f11, f12, f13, f14, f15, f16, f17, f18, f19, f20,
    f21, f22, f23, f24, f25, f26, f27, f28, f29, f30, f31, f32, f33, f34, f35, f36, f37, f38, f39,
    f40, f41, f42, f43, f44, f45, f46, f47,
};
static const uint32_t size[] = {
    sizeof f0, sizeof f1, sizeof f2, sizeof f3, sizeof f4, sizeof f5, sizeof f6, sizeof f7,
    sizeof f8, sizeof f9, sizeof f10, sizeof f11, sizeof f12, sizeof f13, sizeof f14, sizeof f15,
    sizeof f16, sizeof f17, sizeof f18, sizeof f19, sizeof f20, sizeof f21, sizeof f22, sizeof f23,
    sizeof f24, sizeof f25, sizeof f26, sizeof f27, sizeof f28, sizeof f29, sizeof f30, sizeof f31,
    sizeof f32, sizeof f33, sizeof f34, sizeof f35, sizeof f36, sizeof f37, sizeof f38, sizeof f39,
    sizeof f40, sizeof f41, sizeof f42, sizeof f43, sizeof f44, sizeof f45, sizeof f46, sizeof f47,
};

uint32_t bullpen_page_len(uint32_t which) { return size[which]; }

void bullpen_page_copy(uint32_t which, uint8_t *into, size_t len) {
    memcpy(into, data[which], len < size[which] ? len : size[which]);
}
