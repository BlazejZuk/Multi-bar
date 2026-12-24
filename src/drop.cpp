// Files and apps dragged onto a bar from other programs. Works out what is being dragged;
// bar.cpp decides what happens with it.
#include "common.h"
#include <propkey.h>
#include <shobjidl.h>

static std::wstring take(LPWSTR s) {
    std::wstring r = s ? s : L"";
    CoTaskMemFree(s);
    return r;
}
static bool endsWith(const std::wstring& s, const wchar_t* e) {
    size_t n = wcslen(e);
    return s.size() > n && lower(s.substr(s.size() - n)) == e;
}

// A program, a shortcut to one, or an entry from the Start menu's list of apps can be pinned.
static bool appFrom(IShellItem* si, const std::wstring& path, App& out) {
    if (endsWith(path, L".lnk")) {
        out = resolveShortcut(path);
        return endsWith(out.target, L".exe") || !out.aumid.empty();
    }
    LPWSTR s = nullptr;
    if (!path.empty()) {
        if (!endsWith(path, L".exe")) return false;
        out.target = path;
        out.dir = dirName(path);
    } else {
        IShellItem2* i2 = nullptr;
        if (FAILED(si->QueryInterface(IID_PPV_ARGS(&i2)))) return false;
        if (SUCCEEDED(i2->GetString(PKEY_AppUserModel_ID, &s))) out.aumid = take(s);
        i2->Release();
        if (out.aumid.empty()) return false;
    }
    s = nullptr;
    if (SUCCEEDED(si->GetDisplayName(SIGDN_NORMALDISPLAY, &s))) out.name = take(s);
    if (endsWith(out.name, L".exe")) out.name.resize(out.name.size() - 4);
    return true;
}

static Dragged read(IDataObject* data) {
    Dragged d;
    IShellItemArray* arr = nullptr;
    if (FAILED(SHCreateShellItemArrayFromDataObject(data, IID_PPV_ARGS(&arr)))) return d;
    DWORD n = 0;
    arr->GetCount(&n);
    for (DWORD i = 0; i < n; i++) {
        IShellItem* si = nullptr;
        if (FAILED(arr->GetItemAt(i, &si))) continue;
        LPWSTR s = nullptr;
        std::wstring path;
        if (SUCCEEDED(si->GetDisplayName(SIGDN_FILESYSPATH, &s))) path = take(s);
        if (n == 1) d.isApp = appFrom(si, path, d.app);
        if (!path.empty()) d.files.push_back(path);
        si->Release();
    }
    arr->Release();
    return d;
}

struct Target : IDropTarget {
    LONG refs = 1;
    HWND bar;
    DropSite* site;
    Dragged what;
    IDropTargetHelper* helper = nullptr;   // keeps the picture of the dragged file visible
    Target(HWND b, DropSite* s) : bar(b), site(s) {
        CoCreateInstance(CLSID_DragDropHelper, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&helper));
    }
    virtual ~Target() { if (helper) helper->Release(); }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** p) override {
        *p = id == IID_IUnknown || id == IID_IDropTarget ? this : nullptr;
        if (*p) AddRef();
        return *p ? S_OK : E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override {
        LONG n = InterlockedDecrement(&refs);
        if (!n) delete this;
        return n;
    }
    // Never "move": the program that owns the file would delete it.
    DWORD allowed(DWORD want, DWORD can) { return !want ? 0 : can & DROPEFFECT_LINK ? DROPEFFECT_LINK : can & DROPEFFECT_COPY; }
    HRESULT STDMETHODCALLTYPE DragEnter(IDataObject* data, DWORD, POINTL p, DWORD* e) override {
        POINT s = {p.x, p.y};
        what = read(data);
        *e = allowed(site->over(bar, s, what), *e);
        if (helper) helper->DragEnter(bar, data, &s, *e);
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE DragOver(DWORD, POINTL p, DWORD* e) override {
        POINT s = {p.x, p.y};
        *e = allowed(site->over(bar, s, what), *e);
        if (helper) helper->DragOver(&s, *e);
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE DragLeave() override {
        site->leave(bar);
        if (helper) helper->DragLeave();
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE Drop(IDataObject* data, DWORD, POINTL p, DWORD* e) override {
        POINT s = {p.x, p.y};
        *e = allowed(site->over(bar, s, what), *e);
        if (helper) helper->Drop(data, &s, *e);
        site->leave(bar);
        if (*e) site->drop(bar, s, what);
        return S_OK;
    }
};

void acceptDrops(HWND bar, DropSite* site) {
    Target* t = new Target(bar, site);
    HRESULT hr = RegisterDragDrop(bar, t);
    if (FAILED(hr)) logf(L"dropping on the bar is off: 0x%08lx", (unsigned long)hr);
    t->Release();
}
void refuseDrops(HWND bar) { RevokeDragDrop(bar); }
