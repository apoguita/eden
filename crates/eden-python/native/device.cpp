// OURS: the stand-in for the graphics device (`shim/d3d9.h`): keeps the state
// `dx_overlay.cpp` sets, and turns what it draws into triangles and lines of
// ImGui's background list, under every window.

#include "game.h"

#include <DirectXMath.h>
#include <d3d9.h>
#include <imgui.h>

#include <algorithm>
#include <cmath>
#include <cstring>
#include <map>
#include <vector>

using namespace DirectX;

namespace {

struct State {
    std::map<DWORD, DWORD> render;
    std::map<DWORD, D3DMATRIX> transforms;
    DWORD fvf = 0;
    IDirect3DTexture9* texture = nullptr;
    // Set: the DLL's world shader, with the view and the projection in `constants`.
    bool shader = false;
    float constants[32] = {};
};
State g_state;
int g_frame = -1;
// The stencil's shape, convex, in order around; empty: nothing is let through.
std::vector<ImVec2> g_mask;

struct Point { XMFLOAT4 at; ImVec2 uv; ImU32 color; };
constexpr float kNear = 1.0f;

DWORD Render(D3DRENDERSTATETYPE state, DWORD other) {
    const auto at = g_state.render.find(state);
    return at == g_state.render.end() ? other : at->second;
}

XMMATRIX Transform(D3DTRANSFORMSTATETYPE which) {
    const auto at = g_state.transforms.find(which);
    return at == g_state.transforms.end() ? XMMatrixIdentity() : XMLoadFloat4x4(reinterpret_cast<const XMFLOAT4X4*>(&at->second));
}

XMMATRIX ToClip() {
    if (g_state.shader) {
        const auto constant = [](int at) {
            return XMMatrixTranspose(XMLoadFloat4x4(reinterpret_cast<const XMFLOAT4X4*>(g_state.constants + at)));
        };
        return constant(0) * constant(16);
    }
    return Transform(D3DTS_WORLD) * Transform(D3DTS_VIEW) * Transform(D3DTS_PROJECTION);
}

Point Mix(const Point& a, const Point& b, float t) {
    const auto lerp = [t](float x, float y) { return x + (y - x) * t; };
    const ImVec4 ca = ImGui::ColorConvertU32ToFloat4(a.color), cb = ImGui::ColorConvertU32ToFloat4(b.color);
    return {{lerp(a.at.x, b.at.x), lerp(a.at.y, b.at.y), lerp(a.at.z, b.at.z), lerp(a.at.w, b.at.w)},
            {lerp(a.uv.x, b.uv.x), lerp(a.uv.y, b.uv.y)},
            ImGui::ColorConvertFloat4ToU32({lerp(ca.x, cb.x), lerp(ca.y, cb.y), lerp(ca.z, cb.z), lerp(ca.w, cb.w)})};
}

// The part of the convex `shape` where `side` is not negative.
template <typename Side>
void Cut(std::vector<Point>& shape, bool closed, const Side& side) {
    std::vector<Point> out;
    const std::size_t edges = closed ? shape.size() : shape.size() - (shape.empty() ? 0 : 1);
    if (!closed && !shape.empty() && side(shape[0]) >= 0.0f) {
        out.push_back(shape[0]);
    }
    for (std::size_t i = 0; i < edges; ++i) {
        const Point &a = shape[i], &b = shape[(i + 1) % shape.size()];
        const float da = side(a), db = side(b);
        if ((da >= 0.0f) != (db >= 0.0f)) {
            out.push_back(Mix(a, b, da / (da - db)));
        }
        if (db >= 0.0f) {
            out.push_back(b);
        }
    }
    shape = std::move(out);
}

bool InsideMask(const std::vector<Point>& shape, float turn) {
    for (std::size_t i = 0; i < g_mask.size(); ++i) {
        const ImVec2 a = g_mask[i], b = g_mask[(i + 1) % g_mask.size()];
        for (const Point& p : shape) {
            if (((b.x - a.x) * (p.at.y - a.y) - (b.y - a.y) * (p.at.x - a.x)) * turn < 0.0f) {
                return false;
            }
        }
    }
    return true;
}

void CutToMask(std::vector<Point>& shape, bool closed) {
    if (g_mask.size() < 3) {
        shape.clear();
        return;
    }
    // Which way round the mask goes.
    float area = 0.0f;
    ImVec2 low = g_mask[0], high = g_mask[0];
    for (std::size_t i = 0; i < g_mask.size(); ++i) {
        const ImVec2 a = g_mask[i], b = g_mask[(i + 1) % g_mask.size()];
        area += a.x * b.y - a.y * b.x;
        low = {(std::min)(low.x, a.x), (std::min)(low.y, a.y)};
        high = {(std::max)(high.x, a.x), (std::max)(high.y, a.y)};
    }
    const auto all = [&](const auto& outside) { return std::all_of(shape.begin(), shape.end(), outside); };
    if (all([&](const Point& p) { return p.at.x < low.x; }) || all([&](const Point& p) { return p.at.x > high.x; }) ||
        all([&](const Point& p) { return p.at.y < low.y; }) || all([&](const Point& p) { return p.at.y > high.y; })) {
        shape.clear();
        return;
    }
    const float turn = area < 0.0f ? -1.0f : 1.0f;
    if (InsideMask(shape, turn)) {
        return;
    }
    for (std::size_t i = 0; i < g_mask.size() && !shape.empty(); ++i) {
        const ImVec2 a = g_mask[i], b = g_mask[(i + 1) % g_mask.size()];
        Cut(shape, closed, [&](const Point& p) {
            return ((b.x - a.x) * (p.at.y - a.y) - (b.y - a.y) * (p.at.x - a.x)) * turn;
        });
    }
}

// One line (two points) or one triangle, cut to what is in front and in the mask.
void Draw(std::vector<Point> shape, bool screen, bool masked) {
    const bool closed = shape.size() > 2;
    if (!screen) {
        Cut(shape, closed, [](const Point& p) { return p.at.w - kNear; });
        const ImVec2 size = ImGui::GetIO().DisplaySize;
        for (Point& p : shape) {
            p.at.x = (p.at.x / p.at.w + 1.0f) * 0.5f * size.x;
            p.at.y = (1.0f - p.at.y / p.at.w) * 0.5f * size.y;
        }
    }
    if (masked) {
        CutToMask(shape, closed);
    }
    if (shape.size() < 2) {
        return;
    }
    ImDrawList* list = ImGui::GetBackgroundDrawList();
    if (!closed) {
        list->AddLine({shape[0].at.x, shape[0].at.y}, {shape[1].at.x, shape[1].at.y}, shape[0].color);
        return;
    }
    if (shape.size() < 3) {
        return;
    }
    const bool textured = g_state.texture != nullptr && (g_state.fvf & D3DFVF_TEX1) != 0;
    if (textured) {
        list->PushTexture(static_cast<ImTextureID>(reinterpret_cast<std::uintptr_t>(g_state.texture)));
    }
    const ImVec2 white = ImGui::GetFontTexUvWhitePixel();
    const int count = static_cast<int>(shape.size());
    list->PrimReserve((count - 2) * 3, count);
    const unsigned int first = list->_VtxCurrentIdx;
    for (int i = 2; i < count; ++i) {
        for (const unsigned int at : {0u, static_cast<unsigned int>(i - 1), static_cast<unsigned int>(i)}) {
            list->PrimWriteIdx(static_cast<ImDrawIdx>(first + at));
        }
    }
    for (const Point& p : shape) {
        list->PrimWriteVtx({p.at.x, p.at.y}, textured ? p.uv : white, p.color);
    }
    if (textured) {
        list->PopTexture();
    }
}

std::vector<Point> Read(const void* data, UINT count, UINT stride, bool screen) {
    const XMMATRIX to_clip = screen ? XMMatrixIdentity() : ToClip();
    const bool blend = Render(D3DRS_ALPHABLENDENABLE, TRUE) != FALSE;
    std::vector<Point> out(count);
    for (UINT i = 0; i < count; ++i) {
        const auto* bytes = static_cast<const unsigned char*>(data) + std::size_t(i) * stride;
        float at[3];
        std::memcpy(at, bytes, sizeof at);
        bytes += screen ? 16 : 12;
        D3DCOLOR color = 0xFFFFFFFF;
        if (g_state.fvf & D3DFVF_DIFFUSE) {
            std::memcpy(&color, bytes, sizeof color);
            bytes += 4;
        }
        if (g_state.fvf & D3DFVF_TEX1) {
            std::memcpy(&out[i].uv, bytes, sizeof(float) * 2);
        }
        out[i].color = IM_COL32((color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF, blend ? color >> 24 : 0xFF);
        XMStoreFloat4(&out[i].at, screen ? XMVectorSet(at[0], at[1], at[2], 1.0f)
                                         : XMVector4Transform(XMVectorSet(at[0], at[1], at[2], 1.0f), to_clip));
    }
    return out;
}

struct Saved : IDirect3DStateBlock9 { State state; };

}  // namespace

HRESULT IDirect3DStateBlock9::Apply() {
    g_state = static_cast<Saved*>(this)->state;
    return S_OK;
}
ULONG IDirect3DStateBlock9::Release() {
    delete static_cast<Saved*>(this);
    return 0;
}

HRESULT IDirect3DDevice9::SetRenderState(D3DRENDERSTATETYPE state, DWORD value) {
    g_state.render[state] = value;
    return S_OK;
}
HRESULT IDirect3DDevice9::SetFVF(DWORD fvf) {
    g_state.fvf = fvf;
    return S_OK;
}
HRESULT IDirect3DDevice9::SetTexture(DWORD stage, IDirect3DTexture9* texture) {
    if (stage == 0) {
        g_state.texture = texture;
    }
    return S_OK;
}
HRESULT IDirect3DDevice9::SetTransform(D3DTRANSFORMSTATETYPE which, const D3DMATRIX* matrix) {
    g_state.transforms[which] = *matrix;
    return S_OK;
}
HRESULT IDirect3DDevice9::GetTransform(D3DTRANSFORMSTATETYPE which, D3DMATRIX* matrix) {
    XMStoreFloat4x4(reinterpret_cast<XMFLOAT4X4*>(matrix), Transform(which));
    return S_OK;
}
HRESULT IDirect3DDevice9::GetViewport(D3DVIEWPORT9* viewport) {
    *viewport = {0, 0, GW::render::GetViewportWidth(), GW::render::GetViewportHeight(), 0.0f, 1.0f};
    return S_OK;
}
HRESULT IDirect3DDevice9::Clear(DWORD, const D3DRECT*, DWORD flags, D3DCOLOR, float, DWORD) {
    if (flags & D3DCLEAR_STENCIL) {
        g_mask.clear();
    }
    return S_OK;
}
HRESULT IDirect3DDevice9::CreateStateBlock(D3DSTATEBLOCKTYPE, IDirect3DStateBlock9** out) {
    auto* saved = new Saved;
    saved->state = g_state;
    *out = saved;
    return S_OK;
}
HRESULT IDirect3DDevice9::CreateVertexShader(const DWORD*, IDirect3DVertexShader9** out) {
    static IDirect3DVertexShader9 shader;
    *out = &shader;
    return S_OK;
}
HRESULT IDirect3DDevice9::CreatePixelShader(const DWORD*, IDirect3DPixelShader9** out) {
    static IDirect3DPixelShader9 shader;
    *out = &shader;
    return S_OK;
}
HRESULT IDirect3DDevice9::SetVertexShader(IDirect3DVertexShader9* shader) {
    g_state.shader = shader != nullptr;
    return S_OK;
}
HRESULT IDirect3DDevice9::SetVertexShaderConstantF(UINT start, const float* data, UINT count) {
    if (start + count <= 8) {
        std::memcpy(g_state.constants + start * 4, data, sizeof(float) * 4 * count);
    }
    return S_OK;
}

HRESULT IDirect3DDevice9::DrawPrimitiveUP(D3DPRIMITIVETYPE type, UINT count, const void* data, UINT stride) {
    const bool lines = type == D3DPT_LINELIST;
    if (!lines && type != D3DPT_TRIANGLELIST && type != D3DPT_TRIANGLESTRIP && type != D3DPT_TRIANGLEFAN) {
        return E_NOTIMPL;
    }
    const bool screen = (g_state.fvf & D3DFVF_XYZRHW) == D3DFVF_XYZRHW;
    const UINT vertices = lines ? count * 2 : type == D3DPT_TRIANGLELIST ? count * 3 : count + 2;
    // `dx_overlay.cpp`'s `FillCircle` asks for one triangle more than its 193
    // corners hold; the last one is left out rather than read past them.
    const bool circle = type == D3DPT_TRIANGLEFAN && screen && count == 192;
    const std::vector<Point> points = Read(data, circle ? count + 1 : vertices, stride, screen);
    bool masked = false;
    if (Render(D3DRS_STENCILENABLE, FALSE)) {
        const DWORD test = Render(D3DRS_STENCILFUNC, D3DCMP_ALWAYS);
        if (test == D3DCMP_ALWAYS && Render(D3DRS_STENCILPASS, D3DSTENCILOP_KEEP) == D3DSTENCILOP_REPLACE) {
            g_mask.clear();
            for (const Point& p : points) {
                g_mask.emplace_back(p.at.x, p.at.y);
            }
            if (type == D3DPT_TRIANGLESTRIP && g_mask.size() == 4) {
                std::swap(g_mask[2], g_mask[3]);
            }
            return S_OK;
        }
        if (test == D3DCMP_NEVER) {
            return S_OK;
        }
        masked = test == D3DCMP_EQUAL;
    }
    if (Render(D3DRS_COLORWRITEENABLE, 0xF) == 0) {
        return S_OK;
    }
    for (UINT i = 0; i < count; ++i) {
        if (lines) {
            Draw({points[i * 2], points[i * 2 + 1]}, screen, masked);
        } else if (type == D3DPT_TRIANGLELIST) {
            Draw({points[i * 3], points[i * 3 + 1], points[i * 3 + 2]}, screen, masked);
        } else if (type == D3DPT_TRIANGLESTRIP) {
            Draw({points[i], points[i + 1], points[i + 2]}, screen, masked);
        } else if (i + 2 < points.size()) {
            Draw({points[0], points[i + 1], points[i + 2]}, screen, masked);
        }
    }
    return S_OK;
}

IDirect3DDevice9* GW::render::GetDevice() {
    static IDirect3DDevice9 device;
    if (ImGui::GetCurrentContext() == nullptr || !GW::map::GetIsMapLoaded()) {
        return nullptr;
    }
    // Every frame starts from the same state.
    if (g_frame != ImGui::GetFrameCount()) {
        g_frame = ImGui::GetFrameCount();
        g_state = {};
        g_mask.clear();
    }
    return &device;
}
