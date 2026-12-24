# Builds MultiBar.exe, a Windows program. See docs/building.md.
ifeq ($(OS),Windows_NT)
CXX = g++
WINDRES = windres
else
CXX = x86_64-w64-mingw32-g++-posix
WINDRES = x86_64-w64-mingw32-windres
endif
# gcc expects 32-byte places on the stack that Windows does not give: this makes such steps safe
STEPS = -Wa,-muse-unaligned-vector-move
LIBS = -lshell32 -lgdiplus -ldwmapi -lcomctl32 -lshcore -lshlwapi -lole32 -loleaut32 -luuid -lgdi32 -lcomdlg32 -lmfuuid
OBJ = $(patsubst src/%.cpp,build/%.o,$(wildcard src/*.cpp)) build/app.o
MultiBar.exe: $(OBJ)
	$(CXX) -municode -mwindows -static -s -o $@ $^ $(LIBS)
build/%.o: src/%.cpp $(wildcard src/*.h)
	@mkdir -p build
	$(CXX) -std=c++17 -O2 -Wall -municode $(STEPS) -c -o $@ $<
build/app.o: src/app.rc src/app.manifest src/app.ico
	@mkdir -p build
	$(WINDRES) -Isrc -o $@ $<
# The same program with a pretend music player and speakers, for test/features.sh
build/MultiBar-test.exe: $(OBJ) src/media.cpp src/mixer.cpp
	$(CXX) -std=c++17 -O2 -municode -DMULTIBAR_TEST -c -o build/media-test.obj src/media.cpp
	$(CXX) -std=c++17 -O2 -municode -DMULTIBAR_TEST -c -o build/mixer-test.obj src/mixer.cpp
	$(CXX) -municode -mwindows -static -s -o $@ $(filter-out build/media.o build/mixer.o,$(OBJ)) build/media-test.obj build/mixer-test.obj $(LIBS)
clean:
	rm -rf build MultiBar.exe
zip: MultiBar.exe
	rm -rf build/zip && mkdir -p build/zip/MultiBar
	cp MultiBar.exe LICENSE extras/* build/zip/MultiBar/
	cp docs/guide.md build/zip/MultiBar/Guide.md
	cd build/zip && python3 -m zipfile -c ../../MultiBar.zip MultiBar
