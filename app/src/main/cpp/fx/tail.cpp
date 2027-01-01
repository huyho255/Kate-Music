// renders an effect's real impulse response for the decay picture: the level over time in three bands, and how long each takes to fade
#include "tail.h"

#include "dsp.h"
#include "engine.h"
#include "model.h"

#include <algorithm>
#include <cmath>

namespace fx {

extern "C" void kate_response(const float* const*, size_t, int, size_t, float*);

std::vector<float> renderTail(const std::string& type, const std::string& source, const std::vector<std::string>& vars,
                              const std::vector<float>& values, int rate, float seconds, int points) {
    const int total = std::max(Chunk, static_cast<int>(seconds * static_cast<float>(rate)));
    points = std::max(8, points);
    std::vector<float> out(static_cast<size_t>(points) * 4 + 4, -120.0f);

    // the picture shows the effect alone, so a reverb's dry signal is turned down for it
    std::vector<float> knobs = values;
    if (const PluginInfo* info = infoOf(type == "mochy.native" ? source : type)) {
        for (size_t i = 0; i < info->params.size() && i < knobs.size(); i++) {
            const ParamInfo& p = info->params[i];
            if (p.id == "mix") knobs[i] = p.max;
            if (p.id == "dry") knobs[i] = p.min;
        }
    }
    SlotSpec slot;
    slot.type = type;
    slot.source = source;
    slot.vars = vars;
    slot.control = std::make_shared<SlotControl>(0, static_cast<int>(knobs.size()));
    slot.control->set(knobs.data(), static_cast<int>(knobs.size()));
    if (type == "mochy.liveprog") slot.control->report = std::make_shared<ScriptReport>();
    std::string problem;
    std::unique_ptr<Plugin> plugin = makePlugin(slot, rate, Chunk, 2, &problem);
    if (!plugin) return out;
    plugin->update(knobs.data());
    plugin->reset();
    plugin->update(knobs.data());

    std::vector<float> left(static_cast<size_t>(total), 0.0f), right(static_cast<size_t>(total), 0.0f);
    left[0] = right[0] = 1.0f;
    for (int i = 0; i < total; i += Chunk) plugin->process(&left[i], &right[i], std::min(Chunk, total - i));

    std::vector<float> bands[4];
    for (auto& b : bands) b.resize(static_cast<size_t>(total));
    Biquad low, midHigh, midLow, high;
    low.set(FilterShape::LowPass, rate, 250.0f, 0.7071f);
    midHigh.set(FilterShape::HighPass, rate, 250.0f, 0.7071f);
    midLow.set(FilterShape::LowPass, rate, 4000.0f, 0.7071f);
    high.set(FilterShape::HighPass, rate, 4000.0f, 0.7071f);
    for (int i = 0; i < total; i++) {
        float x = (left[i] + right[i]) * 0.5f;
        if (!finite(x)) x = 0.0f;
        bands[0][i] = x;
        bands[1][i] = low.process(x);
        bands[2][i] = midLow.process(midHigh.process(x));
        bands[3][i] = high.process(x);
    }

    const float* data[] = {bands[0].data(), bands[1].data(), bands[2].data(), bands[3].data()};
    kate_response(data, total, rate, points, out.data());
    return out;
}

}  // namespace fx
