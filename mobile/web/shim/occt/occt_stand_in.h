// The few OpenCASCADE names that Format/STEP.hpp mentions. STEP import is left out (left_out.cpp), so nothing is behind them.
#pragma once
#include <memory>
#define Handle(T) std::shared_ptr<T>
struct TopoDS_Shape {};
struct TDocStd_Document {};
struct XCAFDoc_ShapeTool {};
struct XCAFApp_Application { static std::shared_ptr<XCAFApp_Application> GetApplication() { return nullptr; } };
struct Message_ProgressScope {};
struct Message_ProgressIndicator
{
    virtual ~Message_ProgressIndicator() = default;
    virtual bool UserBreak() { return false; }
    virtual void Show(const Message_ProgressScope &, const bool) {}
    double GetPosition() const { return 0.; }
};
