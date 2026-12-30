// OURS: the few parts of Direct3D 9 the DLL's `dx_overlay.cpp` calls, in place
// of the real header. `../device.cpp` turns the drawing into ImGui triangles:
// Eden draws with a graphics library of its own.
//
// Not offered: hiding shapes behind the world, additive light (drawn as plain
// transparency), and drawing into a picture.
#pragma once

#include <windows.h>

#include <d3d9types.h>

struct IDirect3DSurface9 {
    HRESULT GetDesc(D3DSURFACE_DESC*) { return E_NOTIMPL; }
    HRESULT LockRect(D3DLOCKED_RECT*, const RECT*, DWORD) { return E_NOTIMPL; }
    HRESULT UnlockRect() { return E_NOTIMPL; }
    ULONG Release() { return 0; }
};
struct IDirect3DTexture9 {
    HRESULT GetSurfaceLevel(UINT, IDirect3DSurface9**) { return E_NOTIMPL; }
    ULONG Release() { return 0; }
};
using LPDIRECT3DTEXTURE9 = IDirect3DTexture9*;
struct IDirect3DPixelShader9 { ULONG Release() { return 0; } };
struct IDirect3DVertexShader9 { ULONG Release() { return 0; } };
struct IDirect3DIndexBuffer9;

struct IDirect3DDevice9;
struct IDirect3DStateBlock9 {
    HRESULT Apply();
    ULONG Release();
};

struct IDirect3DDevice9 {
    HRESULT SetRenderState(D3DRENDERSTATETYPE state, DWORD value);
    HRESULT SetFVF(DWORD fvf);
    HRESULT SetTexture(DWORD stage, IDirect3DTexture9* texture);
    HRESULT SetTransform(D3DTRANSFORMSTATETYPE which, const D3DMATRIX* matrix);
    HRESULT GetTransform(D3DTRANSFORMSTATETYPE which, D3DMATRIX* matrix);
    HRESULT GetViewport(D3DVIEWPORT9* viewport);
    HRESULT DrawPrimitiveUP(D3DPRIMITIVETYPE type, UINT count, const void* data, UINT stride);
    HRESULT Clear(DWORD, const D3DRECT*, DWORD flags, D3DCOLOR, float, DWORD);
    HRESULT CreateStateBlock(D3DSTATEBLOCKTYPE, IDirect3DStateBlock9** out);
    HRESULT CreateVertexShader(const DWORD*, IDirect3DVertexShader9** out);
    HRESULT SetVertexShader(IDirect3DVertexShader9* shader);
    HRESULT SetVertexShaderConstantF(UINT start, const float* data, UINT count);
    HRESULT CreatePixelShader(const DWORD*, IDirect3DPixelShader9** out);

    HRESULT SetPixelShader(IDirect3DPixelShader9*) { return S_OK; }
    HRESULT SetPixelShaderConstantF(UINT, const float*, UINT) { return S_OK; }
    HRESULT SetSamplerState(DWORD, D3DSAMPLERSTATETYPE, DWORD) { return S_OK; }
    HRESULT SetTextureStageState(DWORD, D3DTEXTURESTAGESTATETYPE, DWORD) { return S_OK; }
    HRESULT SetIndices(IDirect3DIndexBuffer9*) { return S_OK; }
    HRESULT GetRenderTarget(DWORD, IDirect3DSurface9** out) { *out = nullptr; return E_NOTIMPL; }
    HRESULT GetDepthStencilSurface(IDirect3DSurface9** out) { *out = nullptr; return E_NOTIMPL; }
    HRESULT GetRenderTargetData(IDirect3DSurface9*, IDirect3DSurface9*) { return E_NOTIMPL; }
    HRESULT SetRenderTarget(DWORD, IDirect3DSurface9*) { return E_NOTIMPL; }
    HRESULT SetViewport(const D3DVIEWPORT9*) { return E_NOTIMPL; }
    HRESULT StretchRect(IDirect3DSurface9*, const RECT*, IDirect3DSurface9*, const RECT*, D3DTEXTUREFILTERTYPE) { return E_NOTIMPL; }
    HRESULT CreateTexture(UINT, UINT, UINT, DWORD, D3DFORMAT, D3DPOOL, IDirect3DTexture9** out, HANDLE*) { *out = nullptr; return E_NOTIMPL; }
    HRESULT CreateOffscreenPlainSurface(UINT, UINT, D3DFORMAT, D3DPOOL, IDirect3DSurface9** out, HANDLE*) { *out = nullptr; return E_NOTIMPL; }
};
