#include "render/renderer.h"

namespace aa {

struct Renderer::Impl {
  std::shared_ptr<Evaluator> ev;
};
Renderer::Renderer(size_t) : impl_(std::make_unique<Impl>()) {}
Renderer::~Renderer() = default;
void Renderer::setProject(ProjectPtr p) { impl_->ev = std::make_shared<Evaluator>(std::move(p)); }
ProjectPtr Renderer::project() const { return impl_->ev ? impl_->ev->projectPtr() : nullptr; }
std::shared_ptr<Evaluator> Renderer::evaluator() const { return impl_->ev; }
ImagePtr Renderer::renderComp(ItemId comp, double, const RenderOptions& o) {
  auto c = project()->comp(comp);
  Image im((c->width + o.downsample - 1) / o.downsample, (c->height + o.downsample - 1) / o.downsample);
  im.premul = true;
  return share(std::move(im));
}
ImagePtr Renderer::renderLayer(ItemId, LayerId, double, Stage, const RenderOptions&) { return share(Image()); }
AudioBuffer Renderer::renderAudio(ItemId, double, double d, int rate) { return AudioBuffer::silence(size_t(d * rate), rate); }
uint64_t Renderer::frameKey(ItemId, double, const RenderOptions&) { return 0; }
RectD Renderer::contentRect(ItemId comp, LayerId layer, double t, bool includeExtents) {
  auto c = project()->comp(comp);
  auto* l = c ? c->layer(layer) : nullptr;
  return l ? aa::contentRect(*impl_->ev, *c, *l, t, includeExtents) : RectD{};
}
std::vector<RenderProblem> Renderer::problems() const { return {}; }
void Renderer::clearCache() {}
void Renderer::setCacheLimit(size_t) {}
CacheStats Renderer::cacheStats() const { return {}; }

}  // namespace aa
