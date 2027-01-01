// Deterministic sample stream for comparing the original DSP and the Rust port.
#include "splitter.h"
#include "tail.h"
#include <cstdio>
#include <cstdlib>
#include <cmath>
int main(int argc, char** argv) {
    const int rate = argc == 2 ? std::atoi(argv[1]) : 48000;
    stage::Splitter split(rate);
    stage::Tail tail(rate);
    tail.setRoom(6, 7, 3, 0.35f, 0.55f);
    unsigned rng = 47;
    auto noise = [&]() { rng = 1664525 * rng + 1013904223; return float(rng >> 8) / 16777216 - 0.5f; };
    for (int i = 0; i < rate; i++) {
        if (i == rate / 3) tail.setRoom(4, 8, 5, 0.75f, 0.25f);
        if (i == rate / 2) { split.clear(); tail.clear(); }
        if (i % 128 == 0) tail.step(128);
        float x = noise(), y = noise(), frame[9];
        split.push(x, y, frame, frame[6]);
        tail.run(x, frame[7], frame[8]);
        for (float v : frame) if (!std::isfinite(v)) return 1;
        std::fwrite(frame, sizeof(frame), 1, stdout);
    }
}
