// The page for own pictures, animations and drawings. It stands in the designer; see ui.h.
#pragma once
#include "design.h"
#include <functional>
void choosePicture(std::wstring Design::*to);        // asks for a file and brings it in
void bringPackage(const std::wstring& file, std::function<void(bool, const std::wstring&)> then);   // a file with designs and their pictures; its text
void bringPicture(const std::wstring& file, std::wstring Design::*to);
bool drawingOn(POINT p);                             // the mouse moved; true: that is dealt with
void showNow(const RECT& r, const RECT& within, void (*f)());   // designer.cpp
std::vector<std::wstring Design::*> pictureFields();
std::vector<std::wstring> picturesOf(const Design& d);
void coloursFrom(Gdiplus::Bitmap* picture, bool mode);   // designer.cpp: background, accent and text to go with it
void closePaper(const std::vector<std::wstring>& needed);   // deletes the steps on the way to a drawing
