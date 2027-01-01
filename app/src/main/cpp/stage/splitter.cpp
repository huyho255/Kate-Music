#include "splitter.h"

extern "C" {
void* kate_split_new(int, int*);
void kate_split_free(void*);
void kate_split_push(void*, float, float, float*, float*);
void kate_split_clear(void*);
}

namespace stage {
static_assert(BandCount == 6);
Splitter::Splitter(int rate) : state_(kate_split_new(rate, &n_)) {}
Splitter::~Splitter() { kate_split_free(state_); }
void Splitter::push(float l, float r, float* bands, float& sub) {
    kate_split_push(state_, l, r, bands, &sub);
}
void Splitter::clear() { kate_split_clear(state_); }
}
