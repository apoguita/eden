// OURS: the answers behind `shim/game.h`: what Eden gave for this frame.

#include "game.h"

#include "GW/skillbar/skillbar.h"
#include "GW/world_render/world_render.h"
#include "overlay/overlay.h"

#include <DirectXMath.h>
#include <imgui.h>

#include <algorithm>
#include <map>

using namespace DirectX;

namespace {

const eden::World* g_world = nullptr;
HWND g_window = nullptr;
std::uint32_t g_map = 0;
bool g_loaded = false, g_outpost = false, g_observing = false;
GW::Context::Camera g_camera;
float g_fov = 1.0f;
GW::Context::AreaInfo g_area{};
GW::Context::MapContext::Sub1::Sub2 g_planes;
GW::Context::MapContext::Sub1 g_sub1{&g_planes};
GW::Context::MapContext g_context{{}, &g_sub1};
std::vector<std::vector<GW::Context::PathingTrapezoid>> g_cells;
bool g_cells_known = false;
GW::agent::Controlled g_player;
bool g_player_known = false;
GW::Vec2f g_mouse;

std::map<int, GW::world_render::DrawCallback> g_draws;
int g_next_draw = 0, g_since_heartbeat = 0;
bool g_heartbeat = false, g_draws_on = true;
// The DLL's own patience, in frames.
constexpr int kIdleFrames = 30;

XMMATRIX ViewProjection() {
    const XMVECTOR eye = XMVectorSet(g_camera.position.x, g_camera.position.y, g_camera.position.z, 1.0f);
    const XMVECTOR at = XMVectorSet(g_camera.look_at_target.x, g_camera.look_at_target.y, g_camera.look_at_target.z, 1.0f);
    const float width = static_cast<float>(GW::render::GetViewportWidth());
    const float height = static_cast<float>(GW::render::GetViewportHeight());
    return XMMatrixLookAtLH(eye, at, XMVectorSet(0.0f, 0.0f, -1.0f, 0.0f)) *
           XMMatrixPerspectiveFovLH(g_fov, width / height, 1.0f, 100000.0f);
}

float __cdecl ScreenToWorld(GW::Vec3f* out, float x, float y, int far_plane) {
    const XMMATRIX back = XMMatrixInverse(nullptr, ViewProjection());
    XMFLOAT3 point;
    XMStoreFloat3(&point, XMVector3TransformCoord(XMVectorSet(x, y, far_plane ? 0.9f : 0.0f, 1.0f), back));
    *out = {point.x, point.y, point.z};
    return 0.0f;
}

std::uint32_t __cdecl Intersect(GW::Vec3f* from, GW::Vec3f* direction, GW::Vec3f* hit, int*) {
    return g_world != nullptr && g_world->ray(&from->x, &direction->x, &hit->x) != 0;
}

}  // namespace

void eden::SetWorld(std::uintptr_t world, HWND window) {
    g_world = reinterpret_cast<const World*>(world);
    g_window = window;
}
static std::string Asked(std::uint32_t (*eden::World::*how)(const char*, std::uint32_t), const std::string& question) {
    if (g_world == nullptr) {
        return {};
    }
    const std::uint32_t length = (g_world->*how)(question.data(), static_cast<std::uint32_t>(question.size()));
    std::string out(length, '\0');
    g_world->answer(out.data(), length);
    return out;
}
std::string eden::Ask(const std::string& question) { return Asked(&World::ask, question); }
std::string eden::AskBytes(const std::string& question) { return Asked(&World::bytes, question); }
GW::Context::Skill* GW::skillbar::GetSkillConstantData(Constants::SkillID skill_id) {
    // The rows do not change while Eden runs.
    static std::map<std::uint32_t, Context::Skill> known;
    const auto id = static_cast<std::uint32_t>(skill_id);
    auto found = known.find(id);
    if (found == known.end()) {
        const std::string row = eden::AskBytes("skill\t" + std::to_string(id));
        if (row.size() != sizeof(Context::Skill)) {
            return nullptr;
        }
        found = known.emplace(id, Context::Skill{}).first;
        std::copy(row.begin(), row.end(), reinterpret_cast<char*>(&found->second));
    }
    return &found->second;
}
bool GW::Context::Skill::IsUnused() const {
    return std::ranges::find(GW::Constants::unused_skill_ids, skill_id) != std::end(GW::Constants::unused_skill_ids);
}

void eden::SetMap(std::uint32_t id, bool loaded, bool outpost, bool observing) {
    if (id != g_map || loaded != g_loaded) {
        g_cells_known = false;
        g_planes.pmaps.assign(loaded && g_world != nullptr ? g_world->planes() : 0, {});
    }
    g_map = id;
    g_loaded = loaded;
    g_outpost = outpost;
    g_observing = observing;
}
void eden::SetArea(const std::vector<float>& rect, const std::vector<std::uint32_t>& icons) {
    if (rect.size() == 4) {
        std::copy(rect.begin(), rect.end(), g_context.map_boundaries + 1);
    }
    if (icons.size() == 8) {
        g_area = {icons[0], icons[1], icons[2], icons[3], icons[4], icons[5], icons[6], icons[7]};
    }
}
void eden::SetCamera(const std::vector<float>& eye, const std::vector<float>& target, float fov) {
    if (eye.size() == 3 && target.size() == 3) {
        g_camera = {{eye[0], eye[1], eye[2]}, {target[0], target[1], target[2]}};
        g_fov = fov;
    }
    const ImGuiIO& io = ImGui::GetIO();
    g_mouse = {io.MousePos.x / io.DisplaySize.x * 2.0f - 1.0f, 1.0f - io.MousePos.y / io.DisplaySize.y * 2.0f};
}
void eden::SetPlayer(bool known, float z, std::uint32_t plane) {
    g_player_known = known;
    g_player = {z, plane};
}

void eden::DrawWorld() {
    if (g_heartbeat && ++g_since_heartbeat >= kIdleFrames) {
        g_heartbeat = false;
        g_draws.clear();
    }
    IDirect3DDevice9* device = GW::render::GetDevice();
    if (device == nullptr || !g_draws_on) {
        return;
    }
    // A callback may take itself off.
    const auto draws = g_draws;
    for (const auto& [token, draw] : draws) {
        draw(device);
    }
}

GW::Context::Camera* GW::Context::GetCamera() { return g_loaded ? &g_camera : nullptr; }
GW::Context::MapContext* GW::Context::GetMapContext() { return g_loaded ? &g_context : nullptr; }
// The mission map's place on the screen: not offered yet.
GW::Context::GameplayContext* GW::Context::GetGameplayContext() { return nullptr; }
GW::Context::MissionMapContext* GW::Context::GetMissionMapContext() { return nullptr; }
GW::ui::Frame* GW::ui::GetFrameById(std::uint32_t) { return nullptr; }

namespace GW::map {
using MapIntersectFn = std::uint32_t(__cdecl*)(Vec3f*, Vec3f*, Vec3f*, int*);
MapIntersectFn g_map_intersect_func = &Intersect;
bool ResolveMapIntersectFunction() { return true; }
}  // namespace GW::map

bool GW::map::GetIsMapLoaded() { return g_loaded; }
bool GW::map::GetIsObserving() { return g_observing; }
GW::Constants::InstanceType GW::map::GetInstanceType() {
    return !g_loaded ? Constants::InstanceType::Loading
           : g_outpost ? Constants::InstanceType::Outpost : Constants::InstanceType::Explorable;
}
GW::Constants::MapID GW::map::GetMapID() { return static_cast<Constants::MapID>(g_map); }
GW::Context::AreaInfo* GW::map::GetCurrentMapInfo() { return g_loaded ? &g_area : nullptr; }
const GW::Context::PathingMapArray* GW::map::GetPathingMap() {
    if (!g_loaded || g_world == nullptr) {
        return nullptr;
    }
    if (!g_cells_known) {
        g_cells_known = true;
        g_cells.assign(g_planes.pmaps.size(), {});
        for (std::uint32_t plane = 0; plane < g_cells.size(); ++plane) {
            auto& cells = g_cells[plane];
            cells.resize(g_world->cells(plane, nullptr, 0));
            static_assert(sizeof(Context::PathingTrapezoid) == 24);
            if (!cells.empty()) {
                g_world->cells(plane, &cells[0].XTL, static_cast<std::uint32_t>(cells.size()));
            }
            g_planes.pmaps[plane] = {static_cast<std::uint32_t>(cells.size()), cells.data()};
        }
    }
    return &g_planes.pmaps;
}
std::uint32_t GW::map::QueryAltitude(const GamePos& at, float, float& out) {
    return g_world != nullptr && g_world->ground(at.x, at.y, at.zplane, &out) != 0;
}

GW::agent::Controlled* GW::agent::GetControlledCharacter() { return g_player_known ? &g_player : nullptr; }

HWND GW::render::GetWindowHandle() { return g_window; }
bool GW::render::GetIsInRenderLoop() { return true; }
int GW::render::GetIsFullscreen() { return 0; }
std::uint32_t GW::render::GetViewportWidth() { return static_cast<std::uint32_t>(ImGui::GetIO().DisplaySize.x); }
std::uint32_t GW::render::GetViewportHeight() { return static_cast<std::uint32_t>(ImGui::GetIO().DisplaySize.y); }
float GW::render::GetFieldOfView() { return g_fov; }

namespace GW::world_render {
int RegisterDraw(DrawCallback callback) {
    g_draws[g_next_draw] = std::move(callback);
    return g_next_draw++;
}
void UnregisterDraw(int token) { g_draws.erase(token); }
void ClearDraws() { g_draws.clear(); }
bool IsActive() { return g_draws_on; }
std::string GetDiagnostics() { return "Eden: " + std::to_string(g_draws.size()) + " draw callbacks"; }
void SetEnabled(bool enabled) { g_draws_on = enabled; }
void SetDrawOpcode(int) {}
void SetScanEnabled(bool) {}
void Heartbeat() {
    g_since_heartbeat = 0;
    g_heartbeat = true;
}
}  // namespace GW::world_render

namespace PY4GW::overlay {
ScreenToWorldPoint_pt g_screen_to_world_point_func = &ScreenToWorld;
GW::Vec2f* g_ndc_screen_coords = &g_mouse;
bool ResolveScreenToWorldPointFunc() { return true; }
bool ResolveNdcScreenCoords() { return true; }
}  // namespace PY4GW::overlay
