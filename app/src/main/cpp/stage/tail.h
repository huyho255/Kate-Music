// the room's late tail: eight damped delay lines mixed through a hadamard matrix, sized and timed from the room's walls
#pragma once

#include "dsp.h"

namespace stage {

class Tail {
public:
    explicit Tail(float sampleRate);

    // the room in metres and its walls; glided toward over the next blocks, so dragging the size only bends the tail
    void setRoom(float width, float depth, float height, float absorption, float damping);

    // glides toward the room once per block
    void step(int frames);

    // one sample in, the tail's two sides out
    void run(float in, float& left, float& right);

    void clear();

    ~Tail();
    Tail(const Tail&) = delete;
    Tail& operator=(const Tail&) = delete;

private:
    void* state_;
};

}
