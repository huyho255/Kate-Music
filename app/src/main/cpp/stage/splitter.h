// pulls a stereo song apart into what the room can place: the sub under a crossover, then voice, punch, left, right and the ambience pair out of an fft
#pragma once

#include "dsp.h"

namespace stage {

enum Band { BandVocal, BandCenter, BandLeft, BandRight, BandAmbL, BandAmbR, BandCount };

class Splitter {
public:
    explicit Splitter(int sampleRate);

    // how many samples late every band comes out
    int latency() const { return n_; }

    // one stereo frame in, the bands and sub of the frame latency() samples ago out
    void push(float l, float r, float* bands, float& sub);

    void clear();

    ~Splitter();
    Splitter(const Splitter&) = delete;
    Splitter& operator=(const Splitter&) = delete;

private:
    int n_ = 0;
    void* state_;
};

}
