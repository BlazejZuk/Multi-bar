// Checks jump list reading.
//   jumplists self          known file names, and a file in the real layout written and read back
//   jumplists real          reads this PC's own lists; prints counts only, never names
#include "../src/common.h"
#include <cstdio>
static bool writeSample(const wchar_t* file) {
    IStream* s = nullptr;
    if (FAILED(CreateStreamOnHGlobal(nullptr, TRUE, &s))) return false;
    auto put = [&](const void* p, ULONG n) { s->Write(p, n, nullptr); };
    auto dw = [&](DWORD d) { put(&d, 4); };
    auto link = [&](const wchar_t* path, const wchar_t* args, const wchar_t* text) {
        IShellLinkW* l; IPersistStream* p;
        CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&l));
        l->SetPath(path); l->SetArguments(args); l->SetDescription(text);
        l->QueryInterface(IID_PPV_ARGS(&p));
        put(&CLSID_ShellLink, 16); p->Save(s, TRUE); p->Release(); l->Release();
    };
    dw(2); dw(2); dw(0);
    dw(0); WORD n = 4; put(&n, 2); put(L"Tabs", 8); dw(1); link(L"C:\\windows\\notepad.exe", L"one", L"First"); dw(0xBABFFBAB);
    dw(2); dw(2); link(L"C:\\windows\\notepad.exe", L"--new", L"New & window"); link(L"C:\\windows\\notepad.exe", L"--x", L"Other"); dw(0xBABFFBAB);
    HGLOBAL h; GetHGlobalFromStream(s, &h);
    STATSTG st; s->Stat(&st, STATFLAG_NONAME);
    HANDLE f = CreateFileW(file, GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr); DWORD w;
    WriteFile(f, GlobalLock(h), st.cbSize.LowPart, &w, nullptr); CloseHandle(f); s->Release();
    return true;
}
#ifdef _MSC_VER
int wmain(int c, wchar_t** v) {
#else
extern "C" int wmain(int c, wchar_t** v) {
#endif
    CoInitialize(nullptr);
    std::wstring mode = c > 1 ? v[1] : L"self";
    wchar_t dir[MAX_PATH] = L"";
    SHGetFolderPathW(nullptr, CSIDL_RECENT, nullptr, 0, dir);
    std::wstring d = std::wstring(dir) + L"\\CustomDestinations";
    if (mode == L"write") {   // for the app test: a list for the program given as v[2]
        CreateDirectoryW(dir, nullptr); CreateDirectoryW(d.c_str(), nullptr);
        return !writeSample((d + L"\\" + jumpListFileId(v[2]) + L".customDestinations-ms").c_str());
    }
    if (mode == L"self") {
        bool id = jumpListFileId(L"Chrome") == L"5d696d521de238c3";
        writeSample(L"sample.tmp");
        std::vector<JumpItem> j;
        bool ok = readCustomJumpList(L"sample.tmp", L"x", j) && j.size() == 5 && j[0].title == L"Tabs" && j[1].run.args == L"one" &&
                  j[2].title == L"Tasks" && j[3].title == L"New & window" && j[4].run.args == L"--x";
        // A damaged file must be refused, never crash.
        int bad = 0;
        for (int cut = 0; cut < 400; cut += 7) {
            HANDLE f = CreateFileW(L"sample.tmp", GENERIC_READ | GENERIC_WRITE, 0, nullptr, OPEN_EXISTING, 0, nullptr);
            SetFilePointer(f, GetFileSize(f, nullptr) - 7, nullptr, FILE_BEGIN); SetEndOfFile(f); CloseHandle(f);
            std::vector<JumpItem> k; bad += readCustomJumpList(L"sample.tmp", L"x", k);
        }
        DeleteFileW(L"sample.tmp");
        printf("file name %s, content %s (%d lines), damaged files accepted %d\n", id ? "ok" : "WRONG", ok ? "ok" : "WRONG", (int)j.size(), bad);
        return !(id && ok && !bad);
    }
    WIN32_FIND_DATAW fd;
    HANDLE f = FindFirstFileW((d + L"\\*.customDestinations-ms").c_str(), &fd);
    int files = 0, good = 0, entries = 0, untitled = 0;
    if (f != INVALID_HANDLE_VALUE) do {
        std::vector<JumpItem> j; files++;
        bool ok = readCustomJumpList(d + L"\\" + fd.cFileName, L"none", j);
        good += ok;
        for (auto& x : j) if (x.kind == JumpItem::Entry) { entries++; untitled += x.title == baseName(x.run.target); }
        printf("%ls %lu bytes %s, %d lines\n", fd.cFileName, fd.nFileSizeLow, ok ? "read" : "NOT READ", (int)j.size());
    } while (FindNextFileW(f, &fd));
    printf("%d files, %d read, %d entries, %d without a title of their own\n", files, good, entries, untitled);
    for (int i = 2; i < c; i++) {   // program paths: does the app get a list?
        App a; a.target = v[i]; auto j = jumpList(a); int n = 0;
        for (auto& x : j) n += x.kind == JumpItem::Entry;
        printf("%ls: %d entries\n", baseName(v[i]).c_str(), n);
    }
}
