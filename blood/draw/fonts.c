#include <stddef.h>
#include <stdint.h>
#include <string.h>

static const uint8_t regular[] = {
#embed "fonts/Inter-Regular.ttf"
};
static const uint8_t semibold[] = {
#embed "fonts/Inter-SemiBold.ttf"
};
static const uint8_t mono[] = {
#embed "fonts/JetBrainsMonoNL-Regular.ttf"
};

static const uint8_t *const data[] = {regular, semibold, mono};
static const uint32_t size[] = {sizeof regular, sizeof semibold, sizeof mono};

uint32_t bullpen_font_len(uint32_t which) { return size[which]; }

void bullpen_font_copy(uint32_t which, uint8_t *into, uint64_t len) {
    memcpy(into, data[which], len < size[which] ? len : size[which]);
}
