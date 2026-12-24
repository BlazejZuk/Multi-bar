// The recent files and tasks that apps publish for their taskbar button ("jump lists").
// Recent files come from a documented Windows interface. Tasks and custom groups are read
// from the files Windows keeps in Recent\CustomDestinations; the format is not documented,
// so everything read there is checked and an unexpected file simply gives no tasks.
#include "common.h"
#include <atomic>
#include <map>
#include <mutex>
#include <thread>
#include <propkey.h>
#include <propsys.h>
#include <shlwapi.h>
#include <shobjidl.h>

static std::wstring upper(std::wstring s) {
    if (!s.empty()) CharUpperBuffW(&s[0], (DWORD)s.size());
    return s;
}

// Windows names the files after a CRC-64 of the app ID.
std::wstring jumpListFileId(const std::wstring& appId) {
    unsigned long long crc = ~0ull;
    for (wchar_t c : upper(appId))
        for (int b = 0; b < 2; b++) {
            crc ^= b ? c >> 8 : c & 0xFF;
            for (int i = 0; i < 8; i++) crc = crc & 1 ? crc >> 1 ^ 0x92C64265D32139A4ull : crc >> 1;
        }
    wchar_t s[20];
    _snwprintf(s, 20, L"%llx", crc);
    return s;
}

static std::wstring prop(IUnknown* o, const PROPERTYKEY& k) {
    std::wstring out;
    IPropertyStore* ps = nullptr;
    if (FAILED(o->QueryInterface(IID_PPV_ARGS(&ps)))) return out;
    PROPVARIANT v;
    PropVariantInit(&v);
    if (SUCCEEDED(ps->GetValue(k, &v))) {
        if (v.vt == VT_LPWSTR && v.pwszVal) out = v.pwszVal;
        else if (v.vt == VT_BOOL && v.boolVal) out = L"1";
    }
    PropVariantClear(&v);
    ps->Release();
    return out;
}

static std::wstring readable(const std::wstring& s) {   // "@file.dll,-123" names a translated text
    if (s.empty() || s[0] != L'@') return s;
    wchar_t b[512];
    return SUCCEEDED(SHLoadIndirectString(s.c_str(), b, 512, nullptr)) ? b : L"";
}

static bool fromLink(IShellLinkW* l, JumpItem& out) {
    if (!prop(l, PKEY_AppUserModel_IsDestListSeparator).empty()) { out.kind = JumpItem::Separator; return true; }
    wchar_t b[2048] = L"";
    if (l->GetPath(b, 2048, nullptr, 0) != S_OK || !b[0]) return false;   // store app actions have no program to run
    out.run.target = b;
    b[0] = 0;
    if (SUCCEEDED(l->GetArguments(b, 2048))) out.run.args = b;
    b[0] = 0;
    if (SUCCEEDED(l->GetWorkingDirectory(b, 2048))) out.run.dir = b;
    out.title = readable(prop(l, PKEY_Title));
    b[0] = 0;
    if (out.title.empty() && SUCCEEDED(l->GetDescription(b, 2048))) out.title = readable(b);
    if (out.title.empty()) out.title = baseName(out.run.target);
    return true;
}

static bool fromItem(IShellItem* si, JumpItem& out) {
    LPWSTR s = nullptr;
    if (FAILED(si->GetDisplayName(SIGDN_FILESYSPATH, &s)) || !s) return false;
    out.run.target = s;
    CoTaskMemFree(s);
    out.document = true;
    out.title = baseName(out.run.target);
    if (SUCCEEDED(si->GetDisplayName(SIGDN_NORMALDISPLAY, &s)) && s) { out.title = s; CoTaskMemFree(s); }
    return true;
}

static void addRecent(const std::wstring& id, bool frequent, std::vector<JumpItem>& out) {
    IApplicationDocumentLists* lists = nullptr;
    if (FAILED(CoCreateInstance(CLSID_ApplicationDocumentLists, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&lists)))) return;
    IObjectArray* arr = nullptr;
    if (SUCCEEDED(lists->SetAppID(id.c_str())) &&
        SUCCEEDED(lists->GetList(frequent ? ADLT_FREQUENT : ADLT_RECENT, 10, IID_PPV_ARGS(&arr)))) {
        UINT n = 0;
        arr->GetCount(&n);
        std::vector<JumpItem> v;
        for (UINT i = 0; i < n && v.size() < 10; i++) {
            JumpItem j;
            IShellItem* si = nullptr;
            IShellLinkW* sl = nullptr;
            if (SUCCEEDED(arr->GetAt(i, IID_PPV_ARGS(&si)))) { if (fromItem(si, j)) v.push_back(j); si->Release(); }
            else if (SUCCEEDED(arr->GetAt(i, IID_PPV_ARGS(&sl)))) { if (fromLink(sl, j)) v.push_back(j); sl->Release(); }
        }
        if (!v.empty()) {
            JumpItem h;
            h.kind = JumpItem::Header;
            h.title = tr(frequent ? L"Frequent" : L"Recent");
            out.push_back(h);
            out.insert(out.end(), v.begin(), v.end());
        }
        arr->Release();
    }
    lists->Release();
}

// Returns false if the file is missing or not understood.
bool readCustomJumpList(const std::wstring& file, const std::wstring& id, std::vector<JumpItem>& out) {
    HANDLE f = CreateFileW(file.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return false;
    DWORD size = GetFileSize(f, nullptr), got = 0;
    HGLOBAL mem = size >= 12 && size < 4 * 1024 * 1024 ? GlobalAlloc(GMEM_MOVEABLE, size) : nullptr;
    if (mem) { ReadFile(f, GlobalLock(mem), size, &got, nullptr); GlobalUnlock(mem); }
    CloseHandle(f);
    IStream* s = nullptr;
    if (!mem) return false;
    if (got != size || FAILED(CreateStreamOnHGlobal(mem, TRUE, &s))) { GlobalFree(mem); return false; }
    ULARGE_INTEGER end;
    end.QuadPart = size;
    s->SetSize(end);
    auto read = [&](void* p, ULONG n) { ULONG r = 0; return SUCCEEDED(s->Read(p, n, &r)) && r == n; };
    DWORD head[3] = {};   // version, number of groups, reserved
    bool ok = read(head, sizeof head) && head[0] == 2 && head[1] <= 64;
    for (DWORD g = 0; ok && g < head[1]; g++) {
        DWORD type = 0, count = 0, tail = 0;
        ok = read(&type, 4) && type <= 2;
        if (!ok) break;
        std::vector<JumpItem> items;
        JumpItem h;
        h.kind = JumpItem::Header;
        if (type == 1) {   // "put the frequent (1) or recent (2) files here"
            DWORD which = 0;
            ok = read(&which, 4) && read(&tail, 4) && tail == 0xBABFFBAB;
            if (ok) addRecent(id, which == 1, out);
            continue;
        }
        if (type == 0) {
            WORD len = 0;
            ok = read(&len, 2) && len < 1024;
            std::wstring name(ok ? len : 0, 0);
            if (ok && len) ok = read(&name[0], len * 2);
            h.title = readable(name.c_str());
        } else h.title = tr(L"Tasks");
        ok = ok && read(&count, 4) && count <= 512;
        for (DWORD i = 0; ok && i < count; i++) {
            CLSID c;
            ok = read(&c, sizeof c) && c == CLSID_ShellLink;   // nothing but shortcuts is ever created
            if (!ok) break;
            IShellLinkW* l = nullptr;
            IPersistStream* ps = nullptr;
            ok = SUCCEEDED(CoCreateInstance(c, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&l)));
            if (ok) ok = SUCCEEDED(l->QueryInterface(IID_PPV_ARGS(&ps))) && SUCCEEDED(ps->Load(s));
            JumpItem j;
            if (ok && fromLink(l, j)) items.push_back(j);
            if (ps) ps->Release();
            if (l) l->Release();
        }
        ok = ok && read(&tail, 4) && tail == 0xBABFFBAB;
        if (type == 0 && items.size() > 10) items.resize(10);
        if (!items.empty()) {
            out.push_back(h);
            out.insert(out.end(), items.begin(), items.end());
        }
    }
    s->Release();
    return ok;
}

// ---- which app ID a program goes by ---------------------------------------
// Programs that never chose an ID get one from their path, with well-known folders as GUIDs.
static std::wstring idFromPath(const std::wstring& path) {
    static const struct { const wchar_t* var; const wchar_t* sub; const wchar_t* guid; } dirs[] = {
        {L"ProgramW6432", L"", L"{6D809377-6AF0-444B-8957-A3773F02200E}"},
        {L"ProgramFiles(x86)", L"", L"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"},
        {L"SystemRoot", L"\\System32", L"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"},
        {L"SystemRoot", L"\\SysWOW64", L"{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}"},
        {L"SystemRoot", L"", L"{F38BF404-1D43-42F2-9305-67DE0B28FC23}"},
    };
    for (auto& d : dirs) {
        wchar_t b[MAX_PATH] = L"";
        if (!GetEnvironmentVariableW(d.var, b, MAX_PATH)) continue;
        std::wstring p = std::wstring(b) + d.sub + L"\\";
        if (path.size() > p.size() && lower(path.substr(0, p.size())) == lower(p)) return d.guid + path.substr(p.size() - 1);
    }
    return path;
}

// The Start menu knows the ID that a running program does not reveal. Several entries can
// start one program (a web app in Firefox, say), so the plainest one wins.
struct KnownId { std::wstring id; int score; };
using KnownIds = std::map<std::wstring, KnownId>;
static std::mutex g_idsLock;
static KnownIds g_ids;
static ULONGLONG g_idsAt;

static void offer(KnownIds& ids, const std::wstring& target, const std::wstring& id, const std::wstring& args, std::wstring name) {
    if (target.empty() || id.empty()) return;
    std::wstring t = lower(target), stem = baseName(t);
    if (stem.size() > 4) stem.resize(stem.size() - 4);
    name = lower(name);
    // An ID that is only the path again says nothing new.
    int score = 1 + (args.empty() ? 4 : 0) + (name.find(stem) != std::wstring::npos ? 2 : 0) - (id[0] == L'{' ? 8 : 0);
    auto it = ids.find(t);
    if (it == ids.end() || score > it->second.score) ids[t] = {id, score};
}
static void scanShortcuts(const std::wstring& dir, KnownIds& ids, int depth) {
    WIN32_FIND_DATAW fd;
    HANDLE f = FindFirstFileW((dir + L"\\*").c_str(), &fd);
    if (f == INVALID_HANDLE_VALUE) return;
    do {
        std::wstring n = fd.cFileName;
        if (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) {
            if (n != L"." && n != L".." && depth < 4) scanShortcuts(dir + L"\\" + n, ids, depth + 1);
        } else if (n.size() > 4 && lower(n.substr(n.size() - 4)) == L".lnk") {
            App a = resolveShortcut(dir + L"\\" + n);
            offer(ids, a.target, a.aumid, a.args, a.name);
        }
    } while (FindNextFileW(f, &fd));
    FindClose(f);
}
static void scanStartApps(KnownIds& ids) {   // the list behind Start > All apps
    static const PROPERTYKEY target = {{0xb9b4b3fc, 0x2b51, 0x4a42, {0xb5, 0xd8, 0x32, 0x41, 0x46, 0xaf, 0xcf, 0x25}}, 2};
    static const PROPERTYKEY arguments = {{0x436f2667, 0x14e2, 0x4feb, {0xb3, 0x0a, 0x14, 0x6c, 0x53, 0xb5, 0xb6, 0x74}}, 100};
    IShellItem* folder = nullptr;
    if (FAILED(SHCreateItemFromParsingName(L"shell:AppsFolder", nullptr, IID_PPV_ARGS(&folder)))) return;
    IEnumShellItems* all = nullptr;
    if (SUCCEEDED(folder->BindToHandler(nullptr, BHID_EnumItems, IID_PPV_ARGS(&all)))) {
        IShellItem* si = nullptr;
        while (all->Next(1, &si, nullptr) == S_OK) {
            IShellItem2* i2 = nullptr;
            if (SUCCEEDED(si->QueryInterface(IID_PPV_ARGS(&i2)))) {
                auto get = [&](const PROPERTYKEY& k) {
                    LPWSTR v = nullptr;
                    std::wstring r;
                    if (SUCCEEDED(i2->GetString(k, &v)) && v) { r = v; CoTaskMemFree(v); }
                    return r;
                };
                LPWSTR n = nullptr;
                std::wstring name;
                if (SUCCEEDED(si->GetDisplayName(SIGDN_NORMALDISPLAY, &n)) && n) { name = n; CoTaskMemFree(n); }
                offer(ids, get(target), get(PKEY_AppUserModel_ID), get(arguments), name);
                i2->Release();
            }
            si->Release();
        }
        all->Release();
    }
    folder->Release();
}
static void collectIds() {
    KnownIds ids;
    scanStartApps(ids);
    for (int folder : {CSIDL_PROGRAMS, CSIDL_COMMON_PROGRAMS}) {
        wchar_t b[MAX_PATH] = L"";
        if (SUCCEEDED(SHGetFolderPathW(nullptr, folder, nullptr, 0, b))) scanShortcuts(b, ids, 0);
    }
    std::lock_guard<std::mutex> g(g_idsLock);
    g_ids = ids;
    g_idsAt = GetTickCount64();
}
void jumpListPrepare() {   // ahead of the first right-click, off the UI thread
    static std::atomic<bool> busy{false};
    if (busy.exchange(true)) return;
    std::thread([] {
        CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
        collectIds();
        CoUninitialize();
        busy = false;
    }).detach();
}

std::wstring appIdOf(const App& a) {
    if (!a.aumid.empty()) return a.aumid;
    std::wstring t = lower(a.target), exe = baseName(t);
    if (exe == L"explorer.exe") return L"Microsoft.Windows.Explorer";
    if (exe == L"steam.exe") return L"Valve.Steam.Client";   // set by the program itself, recorded nowhere
    ULONGLONG at;
    { std::lock_guard<std::mutex> g(g_idsLock); at = g_idsAt; }
    if (!at) collectIds();
    else if (GetTickCount64() - at > 10 * 60 * 1000) jumpListPrepare();
    std::lock_guard<std::mutex> g(g_idsLock);
    auto it = g_ids.find(t);
    if (it != g_ids.end() && it->second.id[0] != L'{') return it->second.id;
    for (auto& p : g_ids) {
        App start;
        start.target = p.first;
        if (p.first != t && sameApp(start, a)) return p.second.id;   // Discord: its starter is one folder up
    }
    return idFromPath(a.target);
}

std::vector<JumpItem> jumpList(const App& a) {
    std::vector<JumpItem> out;
    std::wstring id = appIdOf(a);
    if (id.empty()) return out;
    wchar_t b[MAX_PATH] = L"";
    SHGetFolderPathW(nullptr, CSIDL_RECENT, nullptr, 0, b);
    std::wstring file = std::wstring(b) + L"\\CustomDestinations\\" + jumpListFileId(id) + L".customDestinations-ms";
    bool custom = readCustomJumpList(file, id, out);
    if (!custom) { out.clear(); addRecent(id, false, out); }
    logf(L"jump list for %ls: %u lines%ls", baseName(a.target).c_str(), (unsigned)out.size(), custom ? L", custom" : L"");
    return out;
}
