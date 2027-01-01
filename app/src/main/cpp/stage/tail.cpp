#include "tail.h"

extern "C" {
void* kate_tail_new(float);
void kate_tail_free(void*);
void kate_tail_room(void*, float, float, float, float, float);
void kate_tail_step(void*, int);
void kate_tail_run(void*, float, float*, float*);
void kate_tail_clear(void*);
}

namespace stage {
Tail::Tail(float rate) : state_(kate_tail_new(rate)) {}
Tail::~Tail() { kate_tail_free(state_); }
void Tail::setRoom(float w, float d, float h, float absorb, float damping) {
    kate_tail_room(state_, w, d, h, absorb, damping);
}
void Tail::step(int frames) { kate_tail_step(state_, frames); }
void Tail::run(float x, float& left, float& right) { kate_tail_run(state_, x, &left, &right); }
void Tail::clear() { kate_tail_clear(state_); }
}
