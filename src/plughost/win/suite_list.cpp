// Every suite After Effects offers, with the names of its members in order. Tables are built from this list: members
// we implement are filled in by the suites_*.cpp files, the others answer with an error and are named in the log.
#include "plughost/win/suites.h"

namespace host {

const SuiteInfo kSuites[] = {
    {"PF AE Adv App Suite", 1,
     "PF_SetProjectDirty PF_SaveProject PF_SaveBackgroundState PF_ForceForeground PF_RestoreBackgroundState "
     "PF_RefreshAllWindows PF_InfoDrawText PF_InfoDrawColor PF_InfoDrawText3 PF_InfoDrawText3Plus"},
    {"PF AE Adv App Suite", 2,
     "PF_SetProjectDirty PF_SaveProject PF_SaveBackgroundState PF_ForceForeground PF_RestoreBackgroundState "
     "PF_RefreshAllWindows PF_InfoDrawText PF_InfoDrawColor PF_InfoDrawText3 PF_InfoDrawText3Plus PF_AppendInfoText"},
    {"PF AE Adv Time Suite", 4,
     "PF_FormatTimeActiveItem PF_FormatTime PF_FormatTimePlus PF_GetTimeDisplayPref PF_TimeCountFrames"},
    {"PF AE Adv Time Suite", 3,
     "PF_FormatTimeActiveItem PF_FormatTime PF_FormatTimePlus PF_GetTimeDisplayPref"},
    {"PF AE Adv Time Suite", 2,
     "PF_FormatTimeActiveItem PF_FormatTime PF_FormatTimePlus PF_GetTimeDisplayPref"},
    {"PF AE Adv Time Suite", 1,
     "PF_FormatTimeActiveItem PF_FormatTime PF_FormatTimePlus PF_GetTimeDisplayPref"},
    {"PF AE Adv Item Suite", 1,
     "PF_MoveTimeStep PF_MoveTimeStepActiveItem PF_TouchActiveItem PF_ForceRerender PF_EffectIsActiveOrEnabled"},
    {"PF Cache On Load Suite", 1,
     "PF_SetNoCacheOnLoad"},
    {"PF AE Channel Suite", 1,
     "PF_GetLayerChannelCount PF_GetLayerChannelIndexedRefAndDesc PF_GetLayerChannelTypedRefAndDesc "
     "PF_CheckoutLayerChannel PF_CheckinLayerChannel"},
    {"PF Handle Suite", 2,
     "host_new_handle host_lock_handle host_unlock_handle host_dispose_handle host_get_handle_size "
     "host_resize_handle"},
    {"PF ANSI Suite", 1,
     "atan atan2 ceil cos exp fabs floor fmod hypot log log10 pow sin sqrt tan sprintf strcpy asin acos"},
    {"PF Pixel Data Suite", 1,
     "get_pixel_data8 get_pixel_data16 get_pixel_data_float"},
    {"PF Pixel Data Suite", 2,
     "get_pixel_data8 get_pixel_data16 get_pixel_data_float get_pixel_data_float_gpu"},
    {"PF Color Suite", 1,
     "RGBtoHLS HLStoRGB RGBtoYIQ YIQtoRGB Luminance Hue Lightness Saturation"},
    {"PF Color16 Suite", 1,
     "RGBtoHLS HLStoRGB RGBtoYIQ YIQtoRGB Luminance Hue Lightness Saturation"},
    {"PF ColorFloat Suite", 1,
     "RGBtoHLS HLStoRGB RGBtoYIQ YIQtoRGB Luminance Hue Lightness Saturation"},
    {"PF Batch Sampling Suite", 1,
     "begin_sampling end_sampling get_batch_func get_batch_func16"},
    {"PF Sampling8 Suite", 1,
     "nn_sample subpixel_sample area_sample"},
    {"PF Sampling16 Suite", 1,
     "nn_sample16 subpixel_sample16 area_sample16"},
    {"PF SamplingFloat Suite", 1,
     "nn_sample_float subpixel_sample_float area_sample_float"},
    {"PF World Suite", 2,
     "PF_NewWorld PF_DisposeWorld PF_GetPixelFormat"},
    {"PF World Suite", 1,
     "new_world dispose_world"},
    {"PF Pixel Format Suite", 2,
     "PF_AddSupportedPixelFormat PF_ClearSupportedPixelFormats"},
    {"PF Pixel Format Suite", 1,
     "AddSupportedPixelFormat ClearSupportedPixelFormats NewWorldOfPixelFormat DisposeWorld GetPixelFormat "
     "GetBlackForPixelFormat GetWhiteForPixelFormat ConvertColorToPixelFormattedData"},
    {"PF Iterate8 Suite", 1,
     "iterate iterate_origin iterate_lut iterate_origin_non_clip_src iterate_generic"},
    {"PF Iterate8 Suite", 2,
     "iterate iterate_origin iterate_lut iterate_origin_non_clip_src iterate_generic"},
    {"PF iterate16 Suite", 1,
     "iterate iterate_origin iterate_origin_non_clip_src"},
    {"PF iterate16 Suite", 2,
     "iterate iterate_origin iterate_origin_non_clip_src"},
    {"PF iterateFloat Suite", 1,
     "iterate iterate_origin iterate_origin_non_clip_src"},
    {"PF iterateFloat Suite", 2,
     "iterate iterate_origin iterate_origin_non_clip_src"},
    {"PF World Transform Suite", 1,
     "composite_rect blend convolve copy copy_hq transfer_rect transform_world"},
    {"PF Fill Matte Suite", 2,
     "fill fill16 fill_float premultiply premultiply_color premultiply_color16 premultiply_color_float"},
    {"PF GPU Device Suite", 1,
     "GetDeviceCount GetDeviceInfo AcquireExclusiveDeviceAccess ReleaseExclusiveDeviceAccess AllocateDeviceMemory "
     "FreeDeviceMemory PurgeDeviceMemory AllocateHostMemory FreeHostMemory PurgeHostMemory CreateGPUWorld "
     "DisposeGPUWorld GetGPUWorldData GetGPUWorldSize GetGPUWorldDeviceIndex"},
    {"PF Path Query Suite", 1,
     "PF_NumPaths PF_PathInfo PF_CheckoutPath PF_CheckinPath"},
    {"PF Path Data Suite", 1,
     "PF_PathIsOpen PF_PathNumSegments PF_PathVertexInfo PF_PathPrepareSegLength PF_PathGetSegLength "
     "PF_PathEvalSegLength PF_PathEvalSegLengthDeriv1 PF_PathCleanupSegLength PF_PathIsInverted PF_PathGetMaskMode "
     "PF_PathGetName"},
    {"PF Param Utils Suite", 3,
     "PF_UpdateParamUI PF_GetCurrentState PF_AreStatesIdentical PF_IsIdenticalCheckout PF_FindKeyframeTime "
     "PF_GetKeyframeCount PF_CheckoutKeyframe PF_CheckinKeyframe PF_KeyIndexToTime"},
    {"PF Param Utils Suite", 2,
     "PF_UpdateParamUI PF_GetCurrentStateObsolete PF_HasParamChangedObsolete "
     "PF_HaveInputsChangedOverTimeSpanObsolete PF_IsIdenticalCheckout PF_FindKeyframeTime PF_GetKeyframeCount "
     "PF_CheckoutKeyframe PF_CheckinKeyframe PF_KeyIndexToTime"},
    {"PF ColorParamSuite", 1,
     "PF_GetFloatingPointColorFromColorDef"},
    {"PF PointParamSuite", 1,
     "PF_GetFloatingPointValueFromPointDef"},
    {"PF AngleParamSuite", 1,
     "PF_GetFloatingPointValueFromAngleDef"},
    {"PF AE App Suite", 1,
     "PF_AppGetBgColor PF_AppGetColor PF_AppGetLanguage PF_GetPersonalInfo PF_GetFontStyleSheet PF_SetCursor "
     "PF_IsRenderEngine PF_AppColorPickerDialog PF_GetMouse PF_InvalidateRect PF_ConvertLocalToGlobal "
     "PF_GetColorAtGlobalPoint PF_CreateNewAppProgressDialog PF_AppProgressDialogUpdate PF_DisposeAppProgressDialog"},
    {"PF AE App Suite", 6,
     "PF_AppGetBgColor PF_AppGetColor PF_GetPersonalInfo PF_GetFontStyleSheet PF_SetCursor PF_IsRenderEngine "
     "PF_AppColorPickerDialog PF_GetMouse PF_InvalidateRect PF_ConvertLocalToGlobal PF_GetColorAtGlobalPoint"},
    {"PF AE App Suite", 7,
     "PF_AppGetBgColor PF_AppGetColor PF_AppGetLanguage PF_GetPersonalInfo PF_GetFontStyleSheet PF_SetCursor "
     "PF_IsRenderEngine PF_AppColorPickerDialog PF_GetMouse PF_InvalidateRect PF_ConvertLocalToGlobal "
     "PF_GetColorAtGlobalPoint"},
    {"PF Effect UI Suite", 1,
     "PF_SetOptionsButtonName"},
    {"PF Effect Custom UI Suite", 2,
     "PF_GetDrawingReference PF_GetContextAsyncManager"},
    {"PF Effect Custom UI Suite", 1,
     "PF_GetDrawingReference"},
    {"PF Effect Custom UI Overlay Theme Suite", 1,
     "PF_GetPreferredForegroundColor PF_GetPreferredShadowColor PF_GetPreferredStrokeWidth "
     "PF_GetPreferredVertexSize PF_GetPreferredShadowOffset PF_StrokePath PF_FillPath PF_FillVertex"},
    {"AE Plugin Helper Suite", 1,
     "PF_GetCurrentTool"},
    {"AE Plugin Helper Suite2", 1,
     "PF_ParseClipboard PF_SetCurrentExtendedTool PF_GetCurrentExtendedTool"},
    {"AE Plugin Helper Suite2", 2,
     "PF_ParseClipboard PF_SetCurrentExtendedTool PF_GetCurrentExtendedTool"},
    {"AEGP Mask Suite", 1,
     "PF_MaskWorldWithPath"},
    {"AEGP Proj Suite", 9,
     "AEGP_GetNumProjects AEGP_GetProjectByIndex AEGP_GetProjectName AEGP_GetProjectPath AEGP_GetProjectRootFolder "
     "AEGP_SaveProjectToPath AEGP_GetProjectTimeDisplay AEGP_SetProjectTimeDisplay AEGP_ProjectIsDirty "
     "AEGP_SaveProjectAs AEGP_NewProject AEGP_OpenProjectFromPath AEGP_GetProjectBitDepth AEGP_SetProjectBitDepth"},
    {"AEGP Proj Suite", 8,
     "AEGP_GetNumProjects AEGP_GetProjectByIndex AEGP_GetProjectName AEGP_GetProjectPath AEGP_GetProjectRootFolder "
     "AEGP_SaveProjectToPath AEGP_GetProjectTimeDisplay AEGP_SetProjectTimeDisplay AEGP_ProjectIsDirty "
     "AEGP_SaveProjectAs AEGP_NewProject AEGP_OpenProjectFromPath AEGP_GetProjectBitDepth AEGP_SetProjectBitDepth"},
    {"AEGP Item Suite", 14,
     "AEGP_GetFirstProjItem AEGP_GetNextProjItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem "
     "AEGP_GetItemType AEGP_GetTypeName AEGP_GetItemName AEGP_SetItemName AEGP_GetItemID AEGP_GetItemFlags "
     "AEGP_SetItemUseProxy AEGP_GetItemParentFolder AEGP_SetItemParentFolder AEGP_GetItemDuration "
     "AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio AEGP_DeleteItem "
     "AEGP_CreateNewFolder AEGP_SetItemCurrentTime AEGP_GetItemComment AEGP_SetItemComment AEGP_GetItemLabel "
     "AEGP_SetItemLabel AEGP_GetItemMRUView"},
    {"AEGP Item Suite", 13,
     "AEGP_GetFirstProjItem AEGP_GetNextProjItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem "
     "AEGP_GetItemType AEGP_GetTypeName AEGP_GetItemName AEGP_SetItemName AEGP_GetItemID AEGP_GetItemFlags "
     "AEGP_SetItemUseProxy AEGP_GetItemParentFolder AEGP_SetItemParentFolder AEGP_GetItemDuration "
     "AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio AEGP_DeleteItem "
     "AEGP_CreateNewFolder AEGP_SetItemCurrentTime AEGP_GetItemCommentLength AEGP_GetItemComment "
     "AEGP_SetItemComment AEGP_GetItemLabel AEGP_SetItemLabel AEGP_GetItemMRUView"},
    {"AEGP Item Suite", 11,
     "AEGP_GetFirstProjItem AEGP_GetNextProjItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem "
     "AEGP_GetItemType AEGP_GetTypeName AEGP_GetItemName AEGP_SetItemName AEGP_GetItemID AEGP_GetItemFlags "
     "AEGP_SetItemUseProxy AEGP_GetItemParentFolder AEGP_SetItemParentFolder AEGP_GetItemDuration "
     "AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio AEGP_DeleteItem "
     "AEGP_CreateNewFolder AEGP_SetItemCurrentTime AEGP_GetItemCommentLength AEGP_GetItemComment "
     "AEGP_SetItemComment AEGP_GetItemLabel AEGP_SetItemLabel AEGP_GetItemMRUView"},
    {"AEGP Item Suite", 10,
     "AEGP_GetFirstProjItem AEGP_GetNextProjItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem "
     "AEGP_GetItemType AEGP_GetTypeName AEGP_GetItemName AEGP_SetItemName AEGP_GetItemID AEGP_GetItemFlags "
     "AEGP_SetItemUseProxy AEGP_GetItemParentFolder AEGP_SetItemParentFolder AEGP_GetItemDuration "
     "AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio AEGP_DeleteItem "
     "AEGP_CreateNewFolder AEGP_SetItemCurrentTime AEGP_GetItemCommentLength AEGP_GetItemComment "
     "AEGP_SetItemComment AEGP_GetItemLabel AEGP_SetItemLabel"},
    {"AEGP Item Suite", 7,
     "AEGP_GetNextItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem AEGP_GetItemType AEGP_GetTypeName "
     "AEGP_GetItemName AEGP_GetItemID AEGP_GetItemFlags AEGP_SetItemUseProxy AEGP_GetItemParentFolder "
     "AEGP_SetItemParentFolder AEGP_GetItemDuration AEGP_GetItemCurrentTime AEGP_GetItemDimensions "
     "AEGP_GetItemPixelAspectRatio AEGP_DeleteItem AEGP_CreateNewFolder AEGP_SetItemCurrentTime "
     "AEGP_GetItemCommentLength AEGP_GetItemComment AEGP_SetItemComment"},
    {"AEGP Item Suite", 6,
     "AEGP_GetNextItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem AEGP_GetItemType AEGP_GetTypeName "
     "AEGP_GetItemName AEGP_GetItemID AEGP_GetItemFlags AEGP_SetItemUseProxy AEGP_GetItemParentFolder "
     "AEGP_GetItemDuration AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio "
     "AEGP_DeleteItem AEGP_CreateNewFolder AEGP_SetItemCurrentTime AEGP_GetItemCommentLength AEGP_GetItemComment "
     "AEGP_SetItemComment"},
    {"AEGP Item Suite", 5,
     "AEGP_GetNextItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem AEGP_GetItemType AEGP_GetTypeName "
     "AEGP_GetItemName AEGP_GetItemID AEGP_GetItemFlags AEGP_SetItemUseProxy AEGP_GetItemParentFolder "
     "AEGP_GetItemDuration AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio "
     "AEGP_DeleteItem AEGP_GetItemSolidColor AEGP_SetSolidColor AEGP_SetSolidDimensions AEGP_CreateNewFolder "
     "AEGP_SetItemCurrentTime"},
    {"AEGP Item Suite", 4,
     "AEGP_GetNextItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem AEGP_GetItemType AEGP_GetTypeName "
     "AEGP_GetItemName AEGP_GetItemID AEGP_GetItemFlags AEGP_SetItemUseProxy AEGP_GetItemParentFolder "
     "AEGP_GetItemDuration AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio "
     "AEGP_DeleteItem AEGP_GetItemSolidColor AEGP_SetSolidColor AEGP_SetSolidDimensions AEGP_CreateNewFolder "
     "AEGP_SetItemCurrentTime AEGP_RenderNewItemSoundData"},
    {"AEGP Item Suite", 3,
     "AEGP_GetNextItem AEGP_GetActiveItem AEGP_IsItemSelected AEGP_SelectItem AEGP_GetItemType AEGP_GetTypeName "
     "AEGP_GetItemName AEGP_GetItemID AEGP_GetItemFlags AEGP_SetItemUseProxy AEGP_GetItemParentFolder "
     "AEGP_GetItemDuration AEGP_GetItemCurrentTime AEGP_GetItemDimensions AEGP_GetItemPixelAspectRatio "
     "AEGP_DeleteItem AEGP_GetItemSolidColor AEGP_CreateNewFolder AEGP_SetItemCurrentTime "
     "AEGP_RenderNewItemSoundData"},
    {"AEGP Item View Suite", 1,
     "AEGP_GetItemViewPlaybackTime"},
    {"AEGP Sound Data Suite", 1,
     "AEGP_NewSoundData AEGP_DisposeSoundData AEGP_GetSoundDataFormat AEGP_LockSoundDataSamples "
     "AEGP_UnlockSoundDataSamples AEGP_GetNumSamples"},
    {"AEGP Comp Suite", 26,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetShowLayerNameOrSourceName "
     "AEGP_SetShowLayerNameOrSourceName AEGP_GetShowBlendModes AEGP_SetShowBlendModes AEGP_GetCompFramerate "
     "AEGP_SetCompFrameRate AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange "
     "AEGP_GetCompSuggestedMotionBlurSamples AEGP_SetCompSuggestedMotionBlurSamples "
     "AEGP_GetCompMotionBlurAdaptiveSampleLimit AEGP_SetCompMotionBlurAdaptiveSampleLimit "
     "AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration "
     "AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp "
     "AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_CreateBoxTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp "
     "AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp "
     "AEGP_GetNewCompMarkerStream AEGP_GetCompDisplayDropFrame AEGP_SetCompDisplayDropFrame "
     "AEGP_ReorderCompSelection"},
    {"AEGP Comp Suite", 25,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetShowLayerNameOrSourceName "
     "AEGP_SetShowLayerNameOrSourceName AEGP_GetShowBlendModes AEGP_SetShowBlendModes AEGP_GetCompFramerate "
     "AEGP_SetCompFrameRate AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange "
     "AEGP_GetCompSuggestedMotionBlurSamples AEGP_SetCompSuggestedMotionBlurSamples "
     "AEGP_GetCompMotionBlurAdaptiveSampleLimit AEGP_SetCompMotionBlurAdaptiveSampleLimit "
     "AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration "
     "AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp "
     "AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_CreateBoxTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp "
     "AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp "
     "AEGP_GetNewCompMarkerStream AEGP_GetCompDisplayDropFrame AEGP_SetCompDisplayDropFrame "
     "AEGP_ReorderCompSelection"},
    {"AEGP Comp Suite", 21,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetShowLayerNameOrSourceName "
     "AEGP_SetShowLayerNameOrSourceName AEGP_GetShowBlendModes AEGP_SetShowBlendModes AEGP_GetCompFramerate "
     "AEGP_SetCompFrameRate AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange "
     "AEGP_GetCompSuggestedMotionBlurSamples AEGP_SetCompSuggestedMotionBlurSamples "
     "AEGP_GetCompMotionBlurAdaptiveSampleLimit AEGP_SetCompMotionBlurAdaptiveSampleLimit "
     "AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration "
     "AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp "
     "AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_CreateBoxTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp "
     "AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp "
     "AEGP_GetNewCompMarkerStream AEGP_GetCompDisplayDropFrame AEGP_SetCompDisplayDropFrame"},
    {"AEGP Comp Suite", 19,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompSuggestedMotionBlurSamples "
     "AEGP_SetCompSuggestedMotionBlurSamples AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration "
     "AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp "
     "AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_CreateBoxTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp "
     "AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp "
     "AEGP_GetNewCompMarkerStream AEGP_GetCompDisplayDropFrame AEGP_SetCompDisplayDropFrame"},
    {"AEGP Comp Suite", 18,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompSuggestedMotionBlurSamples "
     "AEGP_SetCompSuggestedMotionBlurSamples AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration "
     "AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp "
     "AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_CreateBoxTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp "
     "AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp "
     "AEGP_GetNewCompMarkerStream AEGP_GetCompDisplayDropFrame AEGP_SetCompDisplayDropFrame"},
    {"AEGP Comp Suite", 15,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompSuggestedMotionBlurSamples "
     "AEGP_SetCompSuggestedMotionBlurSamples AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration "
     "AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp "
     "AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp AEGP_GetCompFrameDuration "
     "AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp AEGP_GetNewCompMarkerStream"},
    {"AEGP Comp Suite", 14,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompSuggestedMotionBlurSamples "
     "AEGP_SetCompSuggestedMotionBlurSamples AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration "
     "AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp "
     "AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_GetCompDisplayStartTime "
     "AEGP_SetCompDisplayStartTime AEGP_SetCompDuration AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio "
     "AEGP_CreateTextLayerInComp AEGP_SetCompDimensions AEGP_DuplicateComp AEGP_GetCompFrameDuration "
     "AEGP_GetMostRecentlyUsedComp AEGP_CreateVectorLayerInComp AEGP_GetNewCompMarkerStream"},
    {"AEGP Comp Suite", 11,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_SetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompWorkAreaStart "
     "AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp "
     "AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection "
     "AEGP_SetSelection AEGP_GetCompDisplayStartTime AEGP_SetCompDisplayStartTime AEGP_SetCompDuration "
     "AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio AEGP_CreateTextLayerInComp AEGP_SetCompDimensions "
     "AEGP_DuplicateComp AEGP_GetCompFrameDuration AEGP_GetMostRecentlyUsedComp"},
    {"AEGP Comp Suite", 9,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompWorkAreaStart "
     "AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp "
     "AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection "
     "AEGP_SetSelection AEGP_GetCompDisplayStartTime AEGP_SetCompDisplayStartTime AEGP_SetCompDuration "
     "AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio AEGP_CreateTextLayerInComp AEGP_SetCompDimensions "
     "AEGP_DuplicateComp AEGP_GetCompFrameDuration"},
    {"AEGP Comp Suite", 7,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_SetCompFrameRate "
     "AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompWorkAreaStart "
     "AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp "
     "AEGP_CreateCameraInComp AEGP_CreateLightInComp AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection "
     "AEGP_SetSelection AEGP_GetCompDisplayStartTime AEGP_SetCompDisplayStartTime AEGP_SetCompDuration "
     "AEGP_CreateNullInComp AEGP_SetCompPixelAspectRatio AEGP_CreateTextLayerInComp"},
    {"AEGP Comp Suite", 6,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_SetCompDownsampleFactor "
     "AEGP_GetCompBGColor AEGP_GetCompFlags AEGP_GetCompFramerate AEGP_GetCompShutterAnglePhase "
     "AEGP_GetCompShutterFrameRange AEGP_GetCompWorkAreaStart AEGP_GetCompWorkAreaDuration "
     "AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateCameraInComp AEGP_CreateLightInComp "
     "AEGP_CreateComp AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_SetCompDisplayStartTime "
     "AEGP_SetCompDuration AEGP_CreateNullInComp"},
    {"AEGP Comp Suite", 4,
     "AEGP_GetCompFromItem AEGP_GetItemFromComp AEGP_GetCompDownsampleFactor AEGP_GetCompBGColor AEGP_GetCompFlags "
     "AEGP_GetCompFramerate AEGP_GetCompShutterAnglePhase AEGP_GetCompShutterFrameRange AEGP_GetCompWorkAreaStart "
     "AEGP_GetCompWorkAreaDuration AEGP_SetCompWorkAreaStartAndDuration AEGP_CreateSolidInComp AEGP_CreateComp "
     "AEGP_GetNewCollectionFromCompSelection AEGP_SetSelection AEGP_SetCompDisplayStartTime AEGP_SetCompDuration"},
    {"AEGP Memory Suite", 1,
     "AEGP_NewMemHandle AEGP_FreeMemHandle AEGP_LockMemHandle AEGP_UnlockMemHandle AEGP_GetMemHandleSize "
     "AEGP_ResizeMemHandle AEGP_SetMemReportingOn AEGP_GetMemStats"},
    {"AEGP Layer Suite", 15,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer AEGP_GetLayerFromLayerID AEGP_GetLayerLabel AEGP_SetLayerLabel "
     "AEGP_GetLayerSamplingQuality AEGP_SetLayerSamplingQuality AEGP_GetTrackMatteLayer AEGP_SetTrackMatte "
     "AEGP_RemoveTrackMatte"},
    {"AEGP Layer Suite", 14,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer AEGP_GetLayerFromLayerID AEGP_GetLayerLabel AEGP_SetLayerLabel "
     "AEGP_GetLayerSamplingQuality AEGP_SetLayerSamplingQuality"},
    {"AEGP Layer Suite", 13,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer AEGP_GetLayerFromLayerID AEGP_GetLayerLabel AEGP_SetLayerLabel"},
    {"AEGP Layer Suite", 12,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer AEGP_GetLayerFromLayerID"},
    {"AEGP Layer Suite", 11,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer AEGP_GetLayerFromLayerID"},
    {"AEGP Layer Suite", 10,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerSourceItemID AEGP_GetLayerParentComp AEGP_GetLayerName "
     "AEGP_GetLayerQuality AEGP_SetLayerQuality AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn "
     "AEGP_IsLayerAudioReallyOn AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration "
     "AEGP_SetLayerInPointAndDuration AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch "
     "AEGP_SetLayerStretch AEGP_GetLayerTransferMode AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer "
     "AEGP_ReorderLayer AEGP_GetLayerMaskedBounds AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D "
     "AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime "
     "AEGP_ConvertLayerToCompTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform "
     "AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer "
     "AEGP_DuplicateLayer"},
    {"AEGP Layer Suite", 8,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerParentComp AEGP_GetLayerName AEGP_GetLayerQuality AEGP_SetLayerQuality "
     "AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn AEGP_IsLayerAudioReallyOn "
     "AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration AEGP_SetLayerInPointAndDuration "
     "AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch AEGP_SetLayerStretch AEGP_GetLayerTransferMode "
     "AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer AEGP_ReorderLayer AEGP_GetLayerMaskedBounds "
     "AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte "
     "AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime AEGP_ConvertLayerToCompTime "
     "AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform AEGP_GetLayerToWorldXformFromView "
     "AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent AEGP_DeleteLayer"},
    {"AEGP Layer Suite", 5,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerParentComp AEGP_GetLayerName AEGP_GetLayerQuality AEGP_SetLayerQuality "
     "AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn AEGP_IsLayerAudioReallyOn "
     "AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration AEGP_SetLayerInPointAndDuration "
     "AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch AEGP_SetLayerStretch AEGP_GetLayerTransferMode "
     "AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer AEGP_ReorderLayer AEGP_GetLayerMaskedBounds "
     "AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte "
     "AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime AEGP_GetLayerDancingRandValue AEGP_GetLayerID "
     "AEGP_GetLayerToWorldXform AEGP_GetLayerToWorldXformFromView AEGP_SetLayerName"},
    {"AEGP Layer Suite", 7,
     "AEGP_GetCompNumLayers AEGP_GetCompLayerByIndex AEGP_GetActiveLayer AEGP_GetLayerIndex "
     "AEGP_GetLayerSourceItem AEGP_GetLayerParentComp AEGP_GetLayerName AEGP_GetLayerQuality AEGP_SetLayerQuality "
     "AEGP_GetLayerFlags AEGP_SetLayerFlag AEGP_IsLayerVideoReallyOn AEGP_IsLayerAudioReallyOn "
     "AEGP_GetLayerCurrentTime AEGP_GetLayerInPoint AEGP_GetLayerDuration AEGP_SetLayerInPointAndDuration "
     "AEGP_GetLayerOffset AEGP_SetLayerOffset AEGP_GetLayerStretch AEGP_SetLayerStretch AEGP_GetLayerTransferMode "
     "AEGP_SetLayerTransferMode AEGP_IsAddLayerValid AEGP_AddLayer AEGP_ReorderLayer AEGP_GetLayerMaskedBounds "
     "AEGP_GetLayerObjectType AEGP_IsLayer3D AEGP_IsLayer2D AEGP_IsVideoActive AEGP_IsLayerUsedAsTrackMatte "
     "AEGP_DoesLayerHaveTrackMatte AEGP_ConvertCompToLayerTime AEGP_ConvertLayerToCompTime "
     "AEGP_GetLayerDancingRandValue AEGP_GetLayerID AEGP_GetLayerToWorldXform AEGP_GetLayerToWorldXformFromView "
     "AEGP_SetLayerName AEGP_GetLayerParent AEGP_SetLayerParent"},
    {"AEGP Stream Suite", 11,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetValidInterpolations AEGP_GetNewLayerStream "
     "AEGP_GetEffectNumParamStreams AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream "
     "AEGP_GetStreamName AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying "
     "AEGP_GetStreamType AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue "
     "AEGP_GetLayerStreamValue AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression "
     "AEGP_SetExpression AEGP_DuplicateStreamRef AEGP_GetUniqueStreamID"},
    {"AEGP Stream Suite", 10,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetValidInterpolations AEGP_GetNewLayerStream "
     "AEGP_GetEffectNumParamStreams AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream "
     "AEGP_GetStreamName AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying "
     "AEGP_GetStreamType AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue "
     "AEGP_GetLayerStreamValue AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression "
     "AEGP_SetExpression AEGP_DuplicateStreamRef"},
    {"AEGP Stream Suite", 9,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetValidInterpolations AEGP_GetNewLayerStream "
     "AEGP_GetEffectNumParamStreams AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream "
     "AEGP_GetStreamName AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying "
     "AEGP_GetStreamType AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue "
     "AEGP_GetLayerStreamValue AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression "
     "AEGP_SetExpression AEGP_DuplicateStreamRef"},
    {"AEGP Stream Suite", 8,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetValidInterpolations AEGP_GetNewLayerStream "
     "AEGP_GetEffectNumParamStreams AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream "
     "AEGP_GetStreamName AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying "
     "AEGP_GetStreamType AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue "
     "AEGP_GetLayerStreamValue AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression "
     "AEGP_SetExpression AEGP_DuplicateStreamRef"},
    {"AEGP Stream Suite", 7,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetValidInterpolations AEGP_GetNewLayerStream "
     "AEGP_GetEffectNumParamStreams AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream "
     "AEGP_GetStreamName AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying "
     "AEGP_GetStreamType AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue "
     "AEGP_GetLayerStreamValue AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression "
     "AEGP_SetExpression AEGP_DuplicateStreamRef"},
    {"AEGP Stream Suite", 4,
     "AEGP_IsStreamLegal AEGP_CanVaryOverTime AEGP_GetNewLayerStream AEGP_GetEffectNumParamStreams "
     "AEGP_GetNewEffectStreamByIndex AEGP_GetNewMaskStream AEGP_DisposeStream AEGP_GetStreamName "
     "AEGP_GetStreamUnitsText AEGP_GetStreamProperties AEGP_IsStreamTimevarying AEGP_GetStreamType "
     "AEGP_GetNewStreamValue AEGP_DisposeStreamValue AEGP_SetStreamValue AEGP_GetLayerStreamValue "
     "AEGP_GetExpressionState AEGP_SetExpressionState AEGP_GetExpression AEGP_SetExpression"},
    {"AEGP Dynamic Stream Suite", 5,
     "AEGP_GetNewStreamRefForLayer AEGP_GetNewStreamRefForMask AEGP_GetStreamDepth AEGP_GetStreamGroupingType "
     "AEGP_GetNumStreamsInGroup AEGP_GetDynamicStreamFlags AEGP_SetDynamicStreamFlag AEGP_GetNewStreamRefByIndex "
     "AEGP_GetNewStreamRefByMatchname AEGP_DeleteStream AEGP_ReorderStream AEGP_DuplicateStream AEGP_SetStreamName "
     "AEGP_CanAddStream AEGP_AddStream AEGP_GetMatchName AEGP_GetNewParentStreamRef AEGP_GetStreamIsModified "
     "AEGP_GetStreamIndexInParent AEGP_IsSeparationLeader AEGP_AreDimensionsSeparated AEGP_SetDimensionsSeparated "
     "AEGP_GetSeparationFollower AEGP_IsSeparationFollower AEGP_GetSeparationLeader AEGP_GetSeparationDimension"},
    {"AEGP Dynamic Stream Suite", 1,
     "AEGP_GetNewStreamRefForLayer AEGP_GetStreamDepth AEGP_GetStreamGroupingType AEGP_GetNumStreamsInGroup "
     "AEGP_GetDynamicStreamFlags AEGP_SetDynamicStreamFlag AEGP_GetNewStreamRefByIndex "
     "AEGP_GetNewStreamRefByMatchname AEGP_DeleteStream AEGP_ReorderStream AEGP_DuplicateStream AEGP_SetStreamName "
     "AEGP_CanAddStream AEGP_AddStream AEGP_GetMatchName AEGP_GetNewParentStreamRef AEGP_GetStreamIsModified"},
    {"AEGP Dynamic Stream Suite", 2,
     "AEGP_GetNewStreamRefForLayer AEGP_GetStreamDepth AEGP_GetStreamGroupingType AEGP_GetNumStreamsInGroup "
     "AEGP_GetDynamicStreamFlags AEGP_SetDynamicStreamFlag AEGP_GetNewStreamRefByIndex "
     "AEGP_GetNewStreamRefByMatchname AEGP_DeleteStream AEGP_ReorderStream AEGP_DuplicateStream AEGP_SetStreamName "
     "AEGP_CanAddStream AEGP_AddStream AEGP_GetMatchName AEGP_GetNewParentStreamRef AEGP_GetStreamIsModified"},
    {"AEGP Dynamic Stream Suite", 3,
     "AEGP_GetNewStreamRefForLayer AEGP_GetStreamDepth AEGP_GetStreamGroupingType AEGP_GetNumStreamsInGroup "
     "AEGP_GetDynamicStreamFlags AEGP_SetDynamicStreamFlag AEGP_GetNewStreamRefByIndex "
     "AEGP_GetNewStreamRefByMatchname AEGP_DeleteStream AEGP_ReorderStream AEGP_DuplicateStream AEGP_SetStreamName "
     "AEGP_CanAddStream AEGP_AddStream AEGP_GetMatchName AEGP_GetNewParentStreamRef AEGP_GetStreamIsModified "
     "AEGP_GetStreamIndexInParent"},
    {"AEGP Keyframe Suite", 5,
     "AEGP_GetStreamNumKFs AEGP_GetKeyframeTime AEGP_InsertKeyframe AEGP_DeleteKeyframe AEGP_GetNewKeyframeValue "
     "AEGP_SetKeyframeValue AEGP_GetStreamValueDimensionality AEGP_GetStreamTemporalDimensionality "
     "AEGP_GetNewKeyframeSpatialTangents AEGP_SetKeyframeSpatialTangents AEGP_GetKeyframeTemporalEase "
     "AEGP_SetKeyframeTemporalEase AEGP_GetKeyframeFlags AEGP_SetKeyframeFlag AEGP_GetKeyframeInterpolation "
     "AEGP_SetKeyframeInterpolation AEGP_StartAddKeyframes AEGP_AddKeyframes AEGP_SetAddKeyframe "
     "AEGP_EndAddKeyframes AEGP_GetKeyframeLabelColorIndex AEGP_SetKeyframeLabelColorIndex"},
    {"AEGP Keyframe Suite", 4,
     "AEGP_GetStreamNumKFs AEGP_GetKeyframeTime AEGP_InsertKeyframe AEGP_DeleteKeyframe AEGP_GetNewKeyframeValue "
     "AEGP_SetKeyframeValue AEGP_GetStreamValueDimensionality AEGP_GetStreamTemporalDimensionality "
     "AEGP_GetNewKeyframeSpatialTangents AEGP_SetKeyframeSpatialTangents AEGP_GetKeyframeTemporalEase "
     "AEGP_SetKeyframeTemporalEase AEGP_GetKeyframeFlags AEGP_SetKeyframeFlag AEGP_GetKeyframeInterpolation "
     "AEGP_SetKeyframeInterpolation AEGP_StartAddKeyframes AEGP_AddKeyframes AEGP_SetAddKeyframe "
     "AEGP_EndAddKeyframes"},
    {"AEGP Keyframe Suite", 3,
     "AEGP_GetStreamNumKFs AEGP_GetKeyframeTime AEGP_InsertKeyframe AEGP_DeleteKeyframe AEGP_GetNewKeyframeValue "
     "AEGP_SetKeyframeValue AEGP_GetStreamValueDimensionality AEGP_GetStreamTemporalDimensionality "
     "AEGP_GetNewKeyframeSpatialTangents AEGP_SetKeyframeSpatialTangents AEGP_GetKeyframeTemporalEase "
     "AEGP_SetKeyframeTemporalEase AEGP_GetKeyframeFlags AEGP_SetKeyframeFlag AEGP_GetKeyframeInterpolation "
     "AEGP_SetKeyframeInterpolation AEGP_StartAddKeyframes AEGP_AddKeyframes AEGP_SetAddKeyframe "
     "AEGP_EndAddKeyframes"},
    {"AEGP Keyframe Suite", 2,
     "AEGP_GetStreamNumKFs AEGP_GetKeyframeTime AEGP_InsertKeyframe AEGP_DeleteKeyframe AEGP_GetNewKeyframeValue "
     "AEGP_SetKeyframeValue AEGP_GetStreamValueDimensionality AEGP_GetStreamTemporalDimensionality "
     "AEGP_GetNewKeyframeSpatialTangents AEGP_SetKeyframeSpatialTangents AEGP_GetKeyframeTemporalEase "
     "AEGP_SetKeyframeTemporalEase AEGP_GetKeyframeFlags AEGP_SetKeyframeFlag AEGP_GetKeyframeInterpolation "
     "AEGP_SetKeyframeInterpolation AEGP_StartAddKeyframes AEGP_AddKeyframes AEGP_SetAddKeyframe "
     "AEGP_EndAddKeyframes"},
    {"AEGP Keyframe Suite", 1,
     "AEGP_GetStreamNumKFs AEGP_GetKeyframeTime AEGP_InsertKeyframe AEGP_DeleteKeyframe AEGP_GetNewKeyframeValue "
     "AEGP_SetKeyframeValue AEGP_GetStreamValueDimensionality AEGP_GetStreamTemporalDimensionality "
     "AEGP_GetNewKeyframeSpatialTangents AEGP_SetKeyframeSpatialTangents AEGP_GetKeyframeTemporalEase "
     "AEGP_SetKeyframeTemporalEase AEGP_GetKeyframeFlags AEGP_SetKeyframeFlag AEGP_GetKeyframeInterpolation "
     "AEGP_SetKeyframeInterpolation"},
    {"AEGP Text Document Suite", 1,
     "AEGP_GetNewText AEGP_SetText"},
    {"AEGP Marker Suite", 3,
     "AEGP_NewMarker AEGP_DisposeMarker AEGP_DuplicateMarker AEGP_SetMarkerFlag AEGP_GetMarkerFlag "
     "AEGP_GetMarkerString AEGP_SetMarkerString AEGP_CountCuePointParams AEGP_GetIndCuePointParam "
     "AEGP_SetIndCuePointParam AEGP_InsertCuePointParam AEGP_DeleteIndCuePointParam AEGP_SetMarkerDuration "
     "AEGP_GetMarkerDuration AEGP_SetMarkerLabel AEGP_GetMarkerLabel"},
    {"AEGP Marker Suite", 1,
     "AEGP_NewMarker AEGP_DisposeMarker AEGP_DuplicateMarker AEGP_SetMarkerFlag AEGP_GetMarkerFlag "
     "AEGP_GetMarkerString AEGP_SetMarkerString AEGP_CountCuePointParams AEGP_GetIndCuePointParam "
     "AEGP_SetIndCuePointParam AEGP_InsertCuePointParam AEGP_DeleteIndCuePointParam"},
    {"AEGP Marker Suite", 2,
     "AEGP_NewMarker AEGP_DisposeMarker AEGP_DuplicateMarker AEGP_SetMarkerFlag AEGP_GetMarkerFlag "
     "AEGP_GetMarkerString AEGP_SetMarkerString AEGP_CountCuePointParams AEGP_GetIndCuePointParam "
     "AEGP_SetIndCuePointParam AEGP_InsertCuePointParam AEGP_DeleteIndCuePointParam AEGP_SetMarkerDuration "
     "AEGP_GetMarkerDuration"},
    {"AEGP Text Layer Suite", 1,
     "AEGP_GetNewTextOutlines AEGP_DisposeTextOutlines AEGP_GetNumTextOutlines AEGP_GetIndexedTextOutline"},
    {"AEGP Effect Suite", 5,
     "AEGP_GetLayerNumEffects AEGP_GetLayerEffectByIndex AEGP_GetInstalledKeyFromLayerEffect "
     "AEGP_GetEffectParamUnionByIndex AEGP_GetEffectFlags AEGP_SetEffectFlags AEGP_ReorderEffect "
     "AEGP_EffectCallGeneric AEGP_DisposeEffect AEGP_ApplyEffect AEGP_DeleteLayerEffect "
     "AEGP_GetNumInstalledEffects AEGP_GetNextInstalledEffect AEGP_GetEffectName AEGP_GetEffectMatchName "
     "AEGP_GetEffectCategory AEGP_DuplicateEffect AEGP_NumEffectMask AEGP_GetEffectMaskID AEGP_AddEffectMask "
     "AEGP_RemoveEffectMask AEGP_SetEffectMask AEGP_GetIsInternalEffect"},
    {"AEGP Effect Suite", 1,
     "AEGP_GetLayerNumEffects AEGP_GetLayerEffectByIndex AEGP_GetInstalledKeyFromLayerEffect "
     "AEGP_GetEffectParamUnionByIndex AEGP_GetEffectFlags AEGP_SetEffectFlags AEGP_ReorderEffect "
     "AEGP_EffectCallGeneric AEGP_DisposeEffect AEGP_ApplyEffect AEGP_DeleteLayerEffect "
     "AEGP_GetNumInstalledEffects AEGP_GetNextInstalledEffect AEGP_GetEffectName AEGP_GetEffectMatchName "
     "AEGP_GetEffectCategory"},
    {"AEGP Effect Suite", 2,
     "AEGP_GetLayerNumEffects AEGP_GetLayerEffectByIndex AEGP_GetInstalledKeyFromLayerEffect "
     "AEGP_GetEffectParamUnionByIndex AEGP_GetEffectFlags AEGP_SetEffectFlags AEGP_ReorderEffect "
     "AEGP_EffectCallGeneric AEGP_DisposeEffect AEGP_ApplyEffect AEGP_DeleteLayerEffect "
     "AEGP_GetNumInstalledEffects AEGP_GetNextInstalledEffect AEGP_GetEffectName AEGP_GetEffectMatchName "
     "AEGP_GetEffectCategory AEGP_DuplicateEffect"},
    {"AEGP Effect Suite", 3,
     "AEGP_GetLayerNumEffects AEGP_GetLayerEffectByIndex AEGP_GetInstalledKeyFromLayerEffect "
     "AEGP_GetEffectParamUnionByIndex AEGP_GetEffectFlags AEGP_SetEffectFlags AEGP_ReorderEffect "
     "AEGP_EffectCallGeneric AEGP_DisposeEffect AEGP_ApplyEffect AEGP_DeleteLayerEffect "
     "AEGP_GetNumInstalledEffects AEGP_GetNextInstalledEffect AEGP_GetEffectName AEGP_GetEffectMatchName "
     "AEGP_GetEffectCategory AEGP_DuplicateEffect"},
    {"AEGP Effect Suite", 4,
     "AEGP_GetLayerNumEffects AEGP_GetLayerEffectByIndex AEGP_GetInstalledKeyFromLayerEffect "
     "AEGP_GetEffectParamUnionByIndex AEGP_GetEffectFlags AEGP_SetEffectFlags AEGP_ReorderEffect "
     "AEGP_EffectCallGeneric AEGP_DisposeEffect AEGP_ApplyEffect AEGP_DeleteLayerEffect "
     "AEGP_GetNumInstalledEffects AEGP_GetNextInstalledEffect AEGP_GetEffectName AEGP_GetEffectMatchName "
     "AEGP_GetEffectCategory AEGP_DuplicateEffect AEGP_NumEffectMask AEGP_GetEffectMaskID AEGP_AddEffectMask "
     "AEGP_RemoveEffectMask AEGP_SetEffectMask"},
    {"AEGP Layer Mask Suite", 7,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_SetMaskInvert "
     "AEGP_GetMaskMode AEGP_SetMaskMode AEGP_GetMaskMotionBlurState AEGP_SetMaskMotionBlurState "
     "AEGP_GetMaskFeatherFalloff AEGP_SetMaskFeatherFalloff AEGP_GetMaskID AEGP_CreateNewMask "
     "AEGP_DeleteMaskFromLayer AEGP_GetMaskColor AEGP_SetMaskColor AEGP_GetMaskLockState AEGP_SetMaskLockState "
     "AEGP_GetMaskIsRotoBezier AEGP_SetMaskIsRotoBezier AEGP_DuplicateMask"},
    {"AEGP Layer Mask Suite", 6,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_SetMaskInvert "
     "AEGP_GetMaskMode AEGP_SetMaskMode AEGP_GetMaskMotionBlurState AEGP_SetMaskMotionBlurState AEGP_GetMaskID "
     "AEGP_CreateNewMask AEGP_DeleteMaskFromLayer AEGP_GetMaskColor AEGP_SetMaskColor AEGP_GetMaskLockState "
     "AEGP_SetMaskLockState AEGP_GetMaskIsRotoBezier AEGP_SetMaskIsRotoBezier AEGP_DuplicateMask"},
    {"AEGP Layer Mask Suite", 5,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_SetMaskInvert "
     "AEGP_GetMaskMode AEGP_SetMaskMode AEGP_GetMaskMotionBlurState AEGP_SetMaskMotionBlurState AEGP_GetMaskName "
     "AEGP_SetMaskName AEGP_GetMaskID AEGP_CreateNewMask AEGP_DeleteMaskFromLayer AEGP_GetMaskColor "
     "AEGP_SetMaskColor AEGP_GetMaskLockState AEGP_SetMaskLockState AEGP_GetMaskIsRotoBezier "
     "AEGP_SetMaskIsRotoBezier AEGP_DuplicateMask"},
    {"AEGP Layer Mask Suite", 4,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_SetMaskInvert "
     "AEGP_GetMaskMode AEGP_SetMaskMode AEGP_GetMaskMotionBlurState AEGP_SetMaskMotionBlurState AEGP_GetMaskName "
     "AEGP_SetMaskName AEGP_GetMaskID AEGP_CreateNewMask AEGP_DeleteMaskFromLayer AEGP_GetMaskColor "
     "AEGP_SetMaskColor AEGP_GetMaskLockState AEGP_SetMaskLockState AEGP_GetMaskIsRotoBezier "
     "AEGP_SetMaskIsRotoBezier"},
    {"AEGP Layer Mask Suite", 2,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_GetMaskMode "
     "AEGP_GetMaskName AEGP_GetMaskID AEGP_CreateNewMask AEGP_DeleteMaskFromLayer"},
    {"AEGP Layer Mask Suite", 3,
     "AEGP_GetLayerNumMasks AEGP_GetLayerMaskByIndex AEGP_DisposeMask AEGP_GetMaskInvert AEGP_SetMaskInvert "
     "AEGP_GetMaskMode AEGP_SetMaskMode AEGP_GetMaskMotionBlurState AEGP_SetMaskMotionBlurState AEGP_GetMaskName "
     "AEGP_GetMaskID AEGP_CreateNewMask AEGP_DeleteMaskFromLayer"},
    {"AEGP Mask Outline Suite", 5,
     "AEGP_IsMaskOutlineOpen AEGP_SetMaskOutlineOpen AEGP_GetMaskOutlineNumSegments AEGP_GetMaskOutlineVertexInfo "
     "AEGP_SetMaskOutlineVertexInfo AEGP_CreateVertex AEGP_DeleteVertex AEGP_GetMaskOutlineNumFeathers "
     "AEGP_GetMaskOutlineFeatherInfo AEGP_SetMaskOutlineFeatherInfo AEGP_CreateMaskOutlineFeather "
     "AEGP_DeleteMaskOutlineFeather"},
    {"AEGP Mask Outline Suite", 3,
     "AEGP_IsMaskOutlineOpen AEGP_SetMaskOutlineOpen AEGP_GetMaskOutlineNumSegments AEGP_GetMaskOutlineVertexInfo "
     "AEGP_SetMaskOutlineVertexInfo AEGP_CreateVertex AEGP_DeleteVertex"},
    {"AEGP Mask Outline Suite", 2,
     "AEGP_IsMaskOutlineOpen AEGP_GetMaskOutlineNumSegments AEGP_GetMaskOutlineVertexInfo "
     "AEGP_SetMaskOutlineVertexInfo AEGP_CreateVertex AEGP_DeleteVertex"},
    {"AEGP Footage Suite", 11,
     "AEGP_GetMainFootageFromItem AEGP_GetProxyFootageFromItem AEGP_GetFootageNumFiles AEGP_GetFootagePath "
     "AEGP_GetFootageSignature AEGP_NewFootage AEGP_AddFootageToProject AEGP_SetItemProxyFootage "
     "AEGP_ReplaceItemMainFootage AEGP_DisposeFootage AEGP_GetFootageInterpretation AEGP_SetFootageInterpretation "
     "AEGP_GetFootageLayerKey AEGP_NewPlaceholderFootage AEGP_NewPlaceholderFootageWithPath AEGP_NewSolidFootage "
     "AEGP_GetSolidFootageColor AEGP_SetSolidFootageColor AEGP_SetSolidFootageDimensions "
     "AEGP_GetFootageSoundDataFormat AEGP_GetFootageSequenceImportOptions"},
    {"AEGP Register Suite", 6,
     "AEGP_RegisterCommandHook AEGP_RegisterUpdateMenuHook AEGP_RegisterDeathHook AEGP_RegisterVersionHook "
     "AEGP_RegisterAboutStringHook AEGP_RegisterAboutHook AEGP_RegisterArtisan AEGP_RegisterIO "
     "AEGP_RegisterIdleHook AEGP_RegisterTracker AEGP_RegisterInteractiveArtisan "
     "AEGP_RegisterPresetLocalizationString"},
    {"AEGP Command Suite", 1,
     "AEGP_GetUniqueCommand AEGP_InsertMenuCommand AEGP_RemoveMenuCommand AEGP_SetMenuCommandName "
     "AEGP_EnableCommand AEGP_DisableCommand AEGP_CheckMarkMenuCommand AEGP_DoCommand"},
    {"AEGP Utility Suite", 13,
     "AEGP_ReportInfo AEGP_ReportInfoUnicode AEGP_GetDriverPluginInitFuncVersion "
     "AEGP_GetDriverImplementationVersion AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_GetLastErrorMessage "
     "AEGP_StartUndoGroup AEGP_EndUndoGroup AEGP_RegisterWithAEGP AEGP_GetMainHWND AEGP_ShowHideAllFloaters "
     "AEGP_PaintPalGetForeColor AEGP_PaintPalGetBackColor AEGP_PaintPalSetForeColor AEGP_PaintPalSetBackColor "
     "AEGP_CharPalGetFillColor AEGP_CharPalGetStrokeColor AEGP_CharPalSetFillColor AEGP_CharPalSetStrokeColor "
     "AEGP_CharPalIsFillColorUIFrontmost AEGP_ConvertFpLongToHSFRatio AEGP_ConvertHSFRatioToFpLong "
     "AEGP_CauseIdleRoutinesToBeCalled AEGP_GetSuppressInteractiveUI AEGP_WriteToOSConsole AEGP_WriteToDebugLog "
     "AEGP_IsScriptingAvailable AEGP_ExecuteScript AEGP_HostIsActivated AEGP_GetPluginPlatformRef "
     "AEGP_UpdateFontList AEGP_GetPluginPaths"},
    {"AEGP Utility Suite", 11,
     "AEGP_ReportInfo AEGP_GetDriverPluginInitFuncVersion AEGP_GetDriverImplementationVersion "
     "AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_GetLastErrorMessage AEGP_StartUndoGroup AEGP_EndUndoGroup "
     "AEGP_RegisterWithAEGP AEGP_GetMainHWND AEGP_ShowHideAllFloaters AEGP_PaintPalGetForeColor "
     "AEGP_PaintPalGetBackColor AEGP_PaintPalSetForeColor AEGP_PaintPalSetBackColor AEGP_CharPalGetFillColor "
     "AEGP_CharPalGetStrokeColor AEGP_CharPalSetFillColor AEGP_CharPalSetStrokeColor "
     "AEGP_CharPalIsFillColorUIFrontmost AEGP_ConvertFpLongToHSFRatio AEGP_ConvertHSFRatioToFpLong "
     "AEGP_CauseIdleRoutinesToBeCalled AEGP_GetSuppressInteractiveUI AEGP_WriteToOSConsole AEGP_WriteToDebugLog "
     "AEGP_IsScriptingAvailable AEGP_ExecuteScript AEGP_HostIsActivated AEGP_GetPluginPlatformRef "
     "AEGP_UpdateFontList"},
    {"AEGP Utility Suite", 10,
     "AEGP_ReportInfo AEGP_GetDriverPluginInitFuncVersion AEGP_GetDriverImplementationVersion "
     "AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_GetLastErrorMessage AEGP_StartUndoGroup AEGP_EndUndoGroup "
     "AEGP_RegisterWithAEGP AEGP_GetMainHWND AEGP_ShowHideAllFloaters AEGP_PaintPalGetForeColor "
     "AEGP_PaintPalGetBackColor AEGP_PaintPalSetForeColor AEGP_PaintPalSetBackColor AEGP_CharPalGetFillColor "
     "AEGP_CharPalGetStrokeColor AEGP_CharPalSetFillColor AEGP_CharPalSetStrokeColor "
     "AEGP_CharPalIsFillColorUIFrontmost AEGP_ConvertFpLongToHSFRatio AEGP_ConvertHSFRatioToFpLong "
     "AEGP_CauseIdleRoutinesToBeCalled AEGP_GetSuppressInteractiveUI AEGP_WriteToOSConsole AEGP_WriteToDebugLog "
     "AEGP_IsScriptingAvailable AEGP_ExecuteScript AEGP_HostIsActivated AEGP_GetPluginPlatformRef"},
    {"AEGP Utility Suite", 7,
     "AEGP_ReportInfo AEGP_GetDriverPluginInitFuncVersion AEGP_GetDriverImplementationVersion "
     "AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_StartUndoGroup AEGP_EndUndoGroup AEGP_RegisterWithAEGP "
     "AEGP_GetMainHWND AEGP_ShowHideAllFloaters AEGP_PaintPalGetForeColor AEGP_PaintPalGetBackColor "
     "AEGP_PaintPalSetForeColor AEGP_PaintPalSetBackColor AEGP_CharPalGetFillColor AEGP_CharPalGetStrokeColor "
     "AEGP_CharPalSetFillColor AEGP_CharPalSetStrokeColor AEGP_CharPalIsFillColorUIFrontmost "
     "AEGP_ConvertFpLongToHSFRatio AEGP_ConvertHSFRatioToFpLong AEGP_CauseIdleRoutinesToBeCalled "
     "AEGP_GetSuppressInteractiveUI AEGP_WriteToOSConsole AEGP_WriteToDebugLog"},
    {"AEGP Utility Suite", 5,
     "AEGP_ReportInfo AEGP_GetDriverPluginInitFuncVersion AEGP_GetDriverImplementationVersion "
     "AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_StartUndoGroup AEGP_EndUndoGroup AEGP_RegisterWithAEGP "
     "AEGP_GetMainHWND AEGP_ShowHideAllFloaters AEGP_PaintPalGetForeColor AEGP_PaintPalGetBackColor "
     "AEGP_PaintPalSetForeColor AEGP_PaintPalSetBackColor AEGP_CharPalGetFillColor AEGP_CharPalGetStrokeColor "
     "AEGP_CharPalSetFillColor AEGP_CharPalSetStrokeColor AEGP_CharPalIsFillColorUIFrontmost"},
    {"AEGP Utility Suite", 3,
     "AEGP_ReportInfo AEGP_GetDriverPluginInitFuncVersion AEGP_GetDriverImplementationVersion "
     "AEGP_StartQuietErrors AEGP_EndQuietErrors AEGP_StartUndoGroup AEGP_EndUndoGroup AEGP_RegisterWithAEGP "
     "AEGP_GetMainHWND"},
    {"AEGP Math Suite", 1,
     "AEGP_IdentityMatrix4 AEGP_MultiplyMatrix4 AEGP_Matrix3ToMatrix4 AEGP_MultiplyMatrix4by3 AEGP_MatrixDecompose4"},
    {"PF Color Settings Suite", 7,
     "AEGP_GetBlendingTables AEGP_DoesViewHaveColorSpaceXform AEGP_XformWorkingToViewColorSpace "
     "AEGP_GetNewWorkingSpaceColorProfile AEGP_GetNewColorProfileFromICCProfile "
     "AEGP_GetNewICCProfileFromColorProfile AEGP_GetNewColorProfileDescription AEGP_DisposeColorProfile "
     "AEGP_GetColorProfileApproximateGamma AEGP_IsRGBColorProfile AEGP_SetWorkingColorSpace "
     "AEGP_IsOCIOColorManagementUsed AEGP_GetOCIOConfigurationFile AEGP_GetOCIOConfigurationFilePath "
     "AEGPD_GetOCIOWorkingColorSpace AEGPD_GetOCIODisplayColorSpace AEGPD_IsColorSpaceAwareEffectsEnabled "
     "AEGPD_GetLUTInterpolationMethod AEGPD_GetGraphicsWhiteLuminance AEGPD_GetWorkingColorSpaceId"},
    {"PF Color Settings Suite", 1,
     "AEGP_GetBlendingTables"},
    {"PF Color Settings Suite", 3,
     "AEGP_GetBlendingTables AEGP_DoesViewHaveColorSpaceXform AEGP_XformWorkingToViewColorSpace "
     "AEGP_GetNewWorkingSpaceColorProfile AEGP_GetNewColorProfileFromICCProfile "
     "AEGP_GetNewICCProfileFromColorProfile AEGP_GetNewColorProfileDescription AEGP_DisposeColorProfile "
     "AEGP_GetColorProfileApproximateGamma AEGP_IsRGBColorProfile"},
    {"PF Color Settings Suite", 4,
     "AEGP_GetBlendingTables AEGP_DoesViewHaveColorSpaceXform AEGP_XformWorkingToViewColorSpace "
     "AEGP_GetNewWorkingSpaceColorProfile AEGP_GetNewColorProfileFromICCProfile "
     "AEGP_GetNewICCProfileFromColorProfile AEGP_GetNewColorProfileDescription AEGP_DisposeColorProfile "
     "AEGP_GetColorProfileApproximateGamma AEGP_IsRGBColorProfile AEGP_SetWorkingColorSpace"},
    {"PF Color Settings Suite", 5,
     "AEGP_GetBlendingTables AEGP_DoesViewHaveColorSpaceXform AEGP_XformWorkingToViewColorSpace "
     "AEGP_GetNewWorkingSpaceColorProfile AEGP_GetNewColorProfileFromICCProfile "
     "AEGP_GetNewICCProfileFromColorProfile AEGP_GetNewColorProfileDescription AEGP_DisposeColorProfile "
     "AEGP_GetColorProfileApproximateGamma AEGP_IsRGBColorProfile AEGP_SetWorkingColorSpace "
     "AEGP_IsOCIOColorManagementUsed AEGP_GetOCIOConfigurationFile"},
    {"PF Color Settings Suite", 6,
     "AEGP_GetBlendingTables AEGP_DoesViewHaveColorSpaceXform AEGP_XformWorkingToViewColorSpace "
     "AEGP_GetNewWorkingSpaceColorProfile AEGP_GetNewColorProfileFromICCProfile "
     "AEGP_GetNewICCProfileFromColorProfile AEGP_GetNewColorProfileDescription AEGP_DisposeColorProfile "
     "AEGP_GetColorProfileApproximateGamma AEGP_IsRGBColorProfile AEGP_SetWorkingColorSpace "
     "AEGP_IsOCIOColorManagementUsed AEGP_GetOCIOConfigurationFile AEGP_GetOCIOConfigurationFilePath "
     "AEGPD_GetOCIOWorkingColorSpace AEGPD_GetOCIODisplayColorSpace"},
    {"AEGP Render Queue Suite", 1,
     "AEGP_AddCompToRenderQueue AEGP_SetRenderQueueState AEGP_GetRenderQueueState"},
    {"AEGP Render Queue Item Suite", 5,
     "AEGP_GetNumRQItems AEGP_GetRQItemByIndex AEGP_GetNextRQItem AEGP_GetNumOutputModulesForRQItem "
     "AEGP_GetRenderState AEGP_SetRenderState AEGP_GetStartedTime AEGP_GetElapsedTime AEGP_GetLogType "
     "AEGP_SetLogType AEGP_RemoveOutputModule AEGP_GetComment AEGP_SetComment AEGP_GetCompFromRQItem "
     "AEGP_DeleteRQItem"},
    {"AEGP Render Queue Item Suite", 4,
     "AEGP_GetNumRQItems AEGP_GetRQItemByIndex AEGP_GetNextRQItem AEGP_GetNumOutputModulesForRQItem "
     "AEGP_GetRenderState AEGP_SetRenderState AEGP_GetStartedTime AEGP_GetElapsedTime AEGP_GetLogType "
     "AEGP_SetLogType AEGP_RemoveOutputModule AEGP_GetComment AEGP_SetComment AEGP_GetCompFromRQItem "
     "AEGP_DeleteRQItem"},
    {"AEGP Render Queue Item Suite", 3,
     "AEGP_GetNumRQItems AEGP_GetRQItemByIndex AEGP_GetNextRQItem AEGP_GetNumOutputModulesForRQItem "
     "AEGP_GetRenderState AEGP_SetRenderState AEGP_GetStartedTime AEGP_GetElapsedTime AEGP_GetLogType "
     "AEGP_SetLogType AEGP_RemoveOutputModule AEGP_GetComment AEGP_SetComment AEGP_GetCompFromRQItem"},
    {"AEGP Render Queue Item Suite", 1,
     "AEGP_GetNumRQItems AEGP_GetRQItemByIndex AEGP_GetNextRQItem AEGP_GetNumOutputModulesForRQItem "
     "AEGP_GetRenderState AEGP_SetRenderState AEGP_GetStartedTime AEGP_GetElapsedTime AEGP_GetLogType "
     "AEGP_SetLogType AEGP_RemoveOutputModule AEGP_GetComment AEGP_SetComment"},
    {"AEGP Output Module Suite", 4,
     "AEGP_GetOutputModuleByIndex AEGP_GetEmbedOptions AEGP_SetEmbedOptions AEGP_GetPostRenderAction "
     "AEGP_SetPostRenderAction AEGP_GetEnabledOutputs AEGP_SetEnabledOutputs AEGP_GetOutputChannels "
     "AEGP_SetOutputChannels AEGP_GetStretchInfo AEGP_SetStretchInfo AEGP_GetCropInfo AEGP_SetCropInfo "
     "AEGP_GetSoundFormatInfo AEGP_SetSoundFormatInfo AEGP_GetOutputFilePath AEGP_SetOutputFilePath "
     "AEGP_AddDefaultOutputModule AEGP_GetExtraOutputModuleInfo"},
    {"AEGP Canvas Suite", 14,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetLayerAndSubLayerFromLayerContext AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime "
     "AEGP_GetCompDestinationBuffer AEGP_GetROI AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender "
     "AEGP_ReportArtisanProgress AEGP_GetRenderDownsampleFactor AEGP_SetRenderDownsampleFactor AEGP_IsBlankCanvas "
     "AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity AEGP_IsRenderLayerActive "
     "AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus AEGP_GetTrackMatteContext AEGP_RenderTextureWithReceipt "
     "AEGP_GetNumberOfSoftwareEffects AEGP_RenderLayerPlusWithReceipt AEGP_DisposeRenderReceipt "
     "AEGP_CheckRenderReceipt AEGP_GenerateRenderReceipt AEGP_GetNumBinsToRender AEGP_SetNthBin AEGP_GetBinType "
     "AEGP_GetRenderLayerToWorldXform2D3D AEGP_GetPlatformWindowRef AEGP_GetViewportScale AEGP_GetViewportOrigin "
     "AEGP_GetViewportRect AEGP_GetFallowColor AEGP_GetInteractiveBuffer AEGP_GetInteractiveCheckerboard "
     "AEGP_GetInteractiveCheckerboardColors AEGP_GetInteractiveCheckerboardSize AEGP_GetInteractiveCachedBuffer "
     "AEGP_ArtisanMustRenderAsLayer AEGP_GetInteractiveDisplayChannel AEGP_GetInteractiveExposure "
     "AEGP_GetColorTransform AEGP_GetCompShutterTime AEGP_MapCompToLayerTime"},
    {"AEGP Canvas Suite", 4,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetCompRenderTime AEGP_GetCompDestinationBuffer AEGP_GetROI AEGP_RenderLayer AEGP_RenderTexture "
     "AEGP_DisposeTexture AEGP_GetFieldRender AEGP_ReportArtisanProgress AEGP_GetRenderDownsampleFactor "
     "AEGP_IsBlankCanvas AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity "
     "AEGP_IsRenderLayerActive AEGP_SetArtisanLayerProgress"},
    {"AEGP Canvas Suite", 6,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime AEGP_GetCompDestinationBuffer AEGP_GetROI "
     "AEGP_RenderLayer AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender AEGP_ReportArtisanProgress "
     "AEGP_GetRenderDownsampleFactor AEGP_IsBlankCanvas AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds "
     "AEGP_GetRenderOpacity AEGP_IsRenderLayerActive AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus "
     "AEGP_GetTrackMatteContext"},
    {"AEGP Canvas Suite", 9,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime AEGP_GetCompDestinationBuffer AEGP_GetROI "
     "AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender AEGP_ReportArtisanProgress "
     "AEGP_GetRenderDownsampleFactor AEGP_SetRenderDownsampleFactor AEGP_IsBlankCanvas "
     "AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity AEGP_IsRenderLayerActive "
     "AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus AEGP_GetTrackMatteContext AEGP_RenderTextureWithReceipt "
     "AEGP_RenderLayerPlusWithReceipt AEGP_DisposeRenderReceipt AEGP_CheckRenderReceipt AEGP_GetNumBinsToRender "
     "AEGP_SetNthBin AEGP_GetBinType AEGP_GetRenderLayerToWorldXform2D3D AEGP_GetPlatformWindowRef "
     "AEGP_GetViewportScale AEGP_GetViewportOrigin AEGP_GetViewportRect AEGP_GetFallowColor "
     "AEGP_GetInteractiveBuffer AEGP_GetInteractiveCheckerboard AEGP_GetInteractiveCheckerboardColors "
     "AEGP_GetInteractiveCheckerboardSize AEGP_GetInteractiveCachedBuffer AEGP_ArtisanMustRenderAsLayer"},
    {"AEGP Canvas Suite", 10,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime AEGP_GetCompDestinationBuffer AEGP_GetROI "
     "AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender AEGP_ReportArtisanProgress "
     "AEGP_GetRenderDownsampleFactor AEGP_SetRenderDownsampleFactor AEGP_IsBlankCanvas "
     "AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity AEGP_IsRenderLayerActive "
     "AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus AEGP_GetTrackMatteContext AEGP_RenderTextureWithReceipt "
     "AEGP_RenderLayerPlusWithReceipt AEGP_DisposeRenderReceipt AEGP_CheckRenderReceipt AEGP_GetNumBinsToRender "
     "AEGP_SetNthBin AEGP_GetBinType AEGP_GetRenderLayerToWorldXform2D3D AEGP_GetPlatformWindowRef "
     "AEGP_GetViewportScale AEGP_GetViewportOrigin AEGP_GetViewportRect AEGP_GetFallowColor "
     "AEGP_GetInteractiveBuffer AEGP_GetInteractiveCheckerboard AEGP_GetInteractiveCheckerboardColors "
     "AEGP_GetInteractiveCheckerboardSize AEGP_GetInteractiveCachedBuffer AEGP_ArtisanMustRenderAsLayer "
     "AEGP_GetInteractiveDisplayChannel"},
    {"AEGP Canvas Suite", 11,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime AEGP_GetCompDestinationBuffer AEGP_GetROI "
     "AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender AEGP_ReportArtisanProgress "
     "AEGP_GetRenderDownsampleFactor AEGP_SetRenderDownsampleFactor AEGP_IsBlankCanvas "
     "AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity AEGP_IsRenderLayerActive "
     "AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus AEGP_GetTrackMatteContext AEGP_RenderTextureWithReceipt "
     "AEGP_GetNumberOfSoftwareEffects AEGP_RenderLayerPlusWithReceipt AEGP_DisposeRenderReceipt "
     "AEGP_CheckRenderReceipt AEGP_GenerateRenderReceipt AEGP_GetNumBinsToRender AEGP_SetNthBin AEGP_GetBinType "
     "AEGP_GetRenderLayerToWorldXform2D3D AEGP_GetPlatformWindowRef AEGP_GetViewportScale AEGP_GetViewportOrigin "
     "AEGP_GetViewportRect AEGP_GetFallowColor AEGP_GetInteractiveBuffer AEGP_GetInteractiveCheckerboard "
     "AEGP_GetInteractiveCheckerboardColors AEGP_GetInteractiveCheckerboardSize AEGP_GetInteractiveCachedBuffer "
     "AEGP_ArtisanMustRenderAsLayer AEGP_GetInteractiveDisplayChannel"},
    {"AEGP Canvas Suite", 13,
     "AEGP_GetCompToRender AEGP_GetNumLayersToRender AEGP_GetNthLayerContextToRender AEGP_GetLayerFromLayerContext "
     "AEGP_GetLayerAndSubLayerFromLayerContext AEGP_GetTopLayerFromLayerContext AEGP_GetCompRenderTime "
     "AEGP_GetCompDestinationBuffer AEGP_GetROI AEGP_RenderTexture AEGP_DisposeTexture AEGP_GetFieldRender "
     "AEGP_ReportArtisanProgress AEGP_GetRenderDownsampleFactor AEGP_SetRenderDownsampleFactor AEGP_IsBlankCanvas "
     "AEGP_GetRenderLayerToWorldXform AEGP_GetRenderLayerBounds AEGP_GetRenderOpacity AEGP_IsRenderLayerActive "
     "AEGP_SetArtisanLayerProgress AEGP_RenderLayerPlus AEGP_GetTrackMatteContext AEGP_RenderTextureWithReceipt "
     "AEGP_GetNumberOfSoftwareEffects AEGP_RenderLayerPlusWithReceipt AEGP_DisposeRenderReceipt "
     "AEGP_CheckRenderReceipt AEGP_GenerateRenderReceipt AEGP_GetNumBinsToRender AEGP_SetNthBin AEGP_GetBinType "
     "AEGP_GetRenderLayerToWorldXform2D3D AEGP_GetPlatformWindowRef AEGP_GetViewportScale AEGP_GetViewportOrigin "
     "AEGP_GetViewportRect AEGP_GetFallowColor AEGP_GetInteractiveBuffer AEGP_GetInteractiveCheckerboard "
     "AEGP_GetInteractiveCheckerboardColors AEGP_GetInteractiveCheckerboardSize AEGP_GetInteractiveCachedBuffer "
     "AEGP_ArtisanMustRenderAsLayer AEGP_GetInteractiveDisplayChannel AEGP_GetInteractiveExposure "
     "AEGP_GetColorTransform AEGP_GetCompShutterTime"},
    {"AEGP Artisan Util Suite", 1,
     "AEGP_GetGlobalContextFromInstanceContext AEGP_GetInstanceContextFromRenderContext "
     "AEGP_GetInstanceContextFromQueryContext AEGP_GetGlobalData AEGP_GetInstanceData AEGP_GetRenderData"},
    {"AEGP Camera Suite", 2,
     "AEGP_GetCamera AEGP_GetCameraType AEGP_GetDefaultCameraDistanceToImagePlane AEGP_GetCameraFilmSize "
     "AEGP_SetCameraFilmSize"},
    {"AEGP Camera Suite", 1,
     "AEGP_GetCamera AEGP_GetCameraType AEGP_GetDefaultCameraDistanceToImagePlane"},
    {"AEGP Light Suite", 2,
     "AEGP_GetLightType AEGP_SetLightType"},
    {"AEGP Light Suite", 3,
     "AEGP_GetLightType AEGP_SetLightType AEGP_GetLightSource AEGP_SetLightSource"},
    {"AEGP Light Suite", 1,
     "AEGP_GetLightType"},
    {"AEGP QueryXform Suite", 4,
     "AEGP_QueryXformGetSrcType AEGP_QueryXformGetDstType AEGP_QueryXformGetLayer AEGP_QueryXformGetComp "
     "AEGP_QueryXformGetTransformTime AEGP_QueryXformGetViewTime AEGP_QueryXformGetCamera AEGP_QueryXformGetXform "
     "AEGP_QueryXformSetXform AEGP_QueryWindowRef AEGP_QueryWindowClear AEGP_QueryFrozenProxy AEGP_QuerySwapBuffer "
     "AEGP_QueryDrawProcs AEGP_QueryPrepareForLineDrawing AEGP_QueryUnprepareForLineDrawing AEGP_QueryGetData "
     "AEGP_QuerySetData"},
    {"AEGP QueryXform Suite", 1,
     "AEGP_QueryXformGetSrcType AEGP_QueryXformGetDstType AEGP_QueryXformGetLayer AEGP_QueryXformGetComp "
     "AEGP_QueryXformGetTransformTime AEGP_QueryXformGetViewTime AEGP_QueryXformGetCamera AEGP_QueryXformGetXform "
     "AEGP_QueryXformSetXform"},
    {"AEGP Composite Suite", 4,
     "AEGP_ClearAlphaExceptRect AEGP_PrepTrackMatte AEGP_TransferRect AEGP_CopyBits_LQ AEGP_CopyBits_HQ_Straight "
     "AEGP_CopyBits_HQ_Premul"},
    {"AEGP Iterate Suite", 2,
     "AEGP_GetNumThreads AEGP_IterateGeneric"},
    {"AEGP Iterate Suite", 1,
     "AEGP_GetNumThreads AEGP_IterateGeneric"},
    {"AEGP PF Interface Suite", 1,
     "AEGP_GetEffectLayer AEGP_GetNewEffectForEffect AEGP_ConvertEffectToCompTime AEGP_GetEffectCamera "
     "AEGP_GetEffectCameraMatrix"},
    {"AEGP IO In Suite", 8,
     "AEGP_GetInSpecOptionsHandle AEGP_SetInSpecOptionsHandle AEGP_GetInSpecFilePath AEGP_GetInSpecNativeFPS "
     "AEGP_SetInSpecNativeFPS AEGP_GetInSpecDepth AEGP_SetInSpecDepth AEGP_GetInSpecSize AEGP_SetInSpecSize "
     "AEGP_GetInSpecInterlaceLabel AEGP_SetInSpecInterlaceLabel AEGP_GetInSpecAlphaLabel AEGP_SetInSpecAlphaLabel "
     "AEGP_GetInSpecDuration AEGP_SetInSpecDuration AEGP_GetInSpecDimensions AEGP_SetInSpecDimensions "
     "AEGP_InSpecGetRationalDimensions AEGP_GetInSpecHSF AEGP_SetInSpecHSF AEGP_GetInSpecSoundRate "
     "AEGP_SetInSpecSoundRate AEGP_GetInSpecSoundEncoding AEGP_SetInSpecSoundEncoding "
     "AEGP_GetInSpecSoundSampleSize AEGP_SetInSpecSoundSampleSize AEGP_GetInSpecSoundChannels "
     "AEGP_SetInSpecSoundChannels AEGP_AddAuxExtMap AEGP_SetInSpecEmbeddedColorProfile "
     "AEGP_SetInSpecAssignedColorProfile AEGP_GetInSpecNativeStartTime AEGP_SetInSpecNativeStartTime "
     "AEGP_ClearInSpecNativeStartTime AEGP_GetInSpecNativeDisplayDropFrame AEGP_SetInSpecNativeDisplayDropFrame "
     "AEGP_SetInSpecStillSequenceNativeFPS AEGP_SetInSpecColorSpaceFromCICP AEGP_SetInSpecColorSpaceFromCICP2"},
    {"AEGP IO In Suite", 7,
     "AEGP_GetInSpecOptionsHandle AEGP_SetInSpecOptionsHandle AEGP_GetInSpecFilePath AEGP_GetInSpecNativeFPS "
     "AEGP_SetInSpecNativeFPS AEGP_GetInSpecDepth AEGP_SetInSpecDepth AEGP_GetInSpecSize AEGP_SetInSpecSize "
     "AEGP_GetInSpecInterlaceLabel AEGP_SetInSpecInterlaceLabel AEGP_GetInSpecAlphaLabel AEGP_SetInSpecAlphaLabel "
     "AEGP_GetInSpecDuration AEGP_SetInSpecDuration AEGP_GetInSpecDimensions AEGP_SetInSpecDimensions "
     "AEGP_InSpecGetRationalDimensions AEGP_GetInSpecHSF AEGP_SetInSpecHSF AEGP_GetInSpecSoundRate "
     "AEGP_SetInSpecSoundRate AEGP_GetInSpecSoundEncoding AEGP_SetInSpecSoundEncoding "
     "AEGP_GetInSpecSoundSampleSize AEGP_SetInSpecSoundSampleSize AEGP_GetInSpecSoundChannels "
     "AEGP_SetInSpecSoundChannels AEGP_AddAuxExtMap AEGP_SetInSpecEmbeddedColorProfile "
     "AEGP_SetInSpecAssignedColorProfile AEGP_GetInSpecNativeStartTime AEGP_SetInSpecNativeStartTime "
     "AEGP_ClearInSpecNativeStartTime AEGP_GetInSpecNativeDisplayDropFrame AEGP_SetInSpecNativeDisplayDropFrame "
     "AEGP_SetInSpecStillSequenceNativeFPS AEGP_SetInSpecColorSpaceFromCICP"},
    {"AEGP IO In Suite", 6,
     "AEGP_GetInSpecOptionsHandle AEGP_SetInSpecOptionsHandle AEGP_GetInSpecFilePath AEGP_GetInSpecNativeFPS "
     "AEGP_SetInSpecNativeFPS AEGP_GetInSpecDepth AEGP_SetInSpecDepth AEGP_GetInSpecSize AEGP_SetInSpecSize "
     "AEGP_GetInSpecInterlaceLabel AEGP_SetInSpecInterlaceLabel AEGP_GetInSpecAlphaLabel AEGP_SetInSpecAlphaLabel "
     "AEGP_GetInSpecDuration AEGP_SetInSpecDuration AEGP_GetInSpecDimensions AEGP_SetInSpecDimensions "
     "AEGP_InSpecGetRationalDimensions AEGP_GetInSpecHSF AEGP_SetInSpecHSF AEGP_GetInSpecSoundRate "
     "AEGP_SetInSpecSoundRate AEGP_GetInSpecSoundEncoding AEGP_SetInSpecSoundEncoding "
     "AEGP_GetInSpecSoundSampleSize AEGP_SetInSpecSoundSampleSize AEGP_GetInSpecSoundChannels "
     "AEGP_SetInSpecSoundChannels AEGP_AddAuxExtMap AEGP_SetInSpecEmbeddedColorProfile "
     "AEGP_SetInSpecAssignedColorProfile AEGP_GetInSpecNativeStartTime AEGP_SetInSpecNativeStartTime "
     "AEGP_ClearInSpecNativeStartTime AEGP_GetInSpecNativeDisplayDropFrame AEGP_SetInSpecNativeDisplayDropFrame "
     "AEGP_SetInSpecStillSequenceNativeFPS"},
    {"AEGP IO In Suite", 5,
     "AEGP_GetInSpecOptionsHandle AEGP_SetInSpecOptionsHandle AEGP_GetInSpecFilePath AEGP_GetInSpecNativeFPS "
     "AEGP_SetInSpecNativeFPS AEGP_GetInSpecDepth AEGP_SetInSpecDepth AEGP_GetInSpecSize AEGP_SetInSpecSize "
     "AEGP_GetInSpecInterlaceLabel AEGP_SetInSpecInterlaceLabel AEGP_GetInSpecAlphaLabel AEGP_SetInSpecAlphaLabel "
     "AEGP_GetInSpecDuration AEGP_SetInSpecDuration AEGP_GetInSpecDimensions AEGP_SetInSpecDimensions "
     "AEGP_InSpecGetRationalDimensions AEGP_GetInSpecHSF AEGP_SetInSpecHSF AEGP_GetInSpecSoundRate "
     "AEGP_SetInSpecSoundRate AEGP_GetInSpecSoundEncoding AEGP_SetInSpecSoundEncoding "
     "AEGP_GetInSpecSoundSampleSize AEGP_SetInSpecSoundSampleSize AEGP_GetInSpecSoundChannels "
     "AEGP_SetInSpecSoundChannels AEGP_AddAuxExtMap AEGP_SetInSpecEmbeddedColorProfile "
     "AEGP_SetInSpecAssignedColorProfile"},
    {"AEGP IO Out Suite", 9,
     "AEGP_GetOutSpecOptionsHandle AEGP_SetOutSpecOptionsHandle AEGP_GetOutSpecFilePath AEGP_GetOutSpecFPS "
     "AEGP_SetOutSpecNativeFPS AEGP_GetOutSpecDepth AEGP_SetOutSpecDepth AEGP_GetOutSpecInterlaceLabel "
     "AEGP_SetOutSpecInterlaceLabel AEGP_GetOutSpecAlphaLabel AEGP_SetOutSpecAlphaLabel AEGP_GetOutSpecDuration "
     "AEGP_SetOutSpecDuration AEGP_GetOutSpecDimensions AEGP_GetOutSpecHSF AEGP_SetOutSpecHSF "
     "AEGP_GetOutSpecSoundRate AEGP_SetOutSpecSoundRate AEGP_GetOutSpecSoundEncoding AEGP_SetOutSpecSoundEncoding "
     "AEGP_GetOutSpecSoundSampleSize AEGP_SetOutSpecSoundSampleSize AEGP_GetOutSpecSoundChannels "
     "AEGP_SetOutSpecSoundChannels AEGP_GetOutSpecIsStill AEGP_GetOutSpecPosterTime AEGP_GetOutSpecStartFrame "
     "AEGP_GetOutSpecPullDown AEGP_GetOutSpecIsMissing AEGP_GetOutSpecShouldEmbedICCProfile "
     "AEGP_GetNewOutSpecColorProfile AEGP_GetOutSpecOutputModule AEGP_GetOutSpecStartTime AEGP_GetOutSpecFrameTime "
     "AEGP_GetOutSpecIsDropFrame AEGP_GetOutSpecColorSpaceAsCICPIfCompatible"},
    {"AEGP IO Out Suite", 8,
     "AEGP_GetOutSpecOptionsHandle AEGP_SetOutSpecOptionsHandle AEGP_GetOutSpecFilePath AEGP_GetOutSpecFPS "
     "AEGP_SetOutSpecNativeFPS AEGP_GetOutSpecDepth AEGP_SetOutSpecDepth AEGP_GetOutSpecInterlaceLabel "
     "AEGP_SetOutSpecInterlaceLabel AEGP_GetOutSpecAlphaLabel AEGP_SetOutSpecAlphaLabel AEGP_GetOutSpecDuration "
     "AEGP_SetOutSpecDuration AEGP_GetOutSpecDimensions AEGP_GetOutSpecHSF AEGP_SetOutSpecHSF "
     "AEGP_GetOutSpecSoundRate AEGP_SetOutSpecSoundRate AEGP_GetOutSpecSoundEncoding AEGP_SetOutSpecSoundEncoding "
     "AEGP_GetOutSpecSoundSampleSize AEGP_SetOutSpecSoundSampleSize AEGP_GetOutSpecSoundChannels "
     "AEGP_SetOutSpecSoundChannels AEGP_GetOutSpecIsStill AEGP_GetOutSpecPosterTime AEGP_GetOutSpecStartFrame "
     "AEGP_GetOutSpecPullDown AEGP_GetOutSpecIsMissing AEGP_GetOutSpecShouldEmbedICCProfile "
     "AEGP_GetNewOutSpecColorProfile AEGP_GetOutSpecOutputModule AEGP_GetOutSpecStartTime AEGP_GetOutSpecFrameTime "
     "AEGP_GetOutSpecIsDropFrame"},
    {"AEGP IO Out Suite", 7,
     "AEGP_GetOutSpecOptionsHandle AEGP_SetOutSpecOptionsHandle AEGP_GetOutSpecFilePath AEGP_GetOutSpecFPS "
     "AEGP_SetOutSpecNativeFPS AEGP_GetOutSpecDepth AEGP_SetOutSpecDepth AEGP_GetOutSpecInterlaceLabel "
     "AEGP_SetOutSpecInterlaceLabel AEGP_GetOutSpecAlphaLabel AEGP_SetOutSpecAlphaLabel AEGP_GetOutSpecDuration "
     "AEGP_SetOutSpecDuration AEGP_GetOutSpecDimensions AEGP_GetOutSpecHSF AEGP_SetOutSpecHSF "
     "AEGP_GetOutSpecSoundRate AEGP_SetOutSpecSoundRate AEGP_GetOutSpecSoundEncoding AEGP_SetOutSpecSoundEncoding "
     "AEGP_GetOutSpecSoundSampleSize AEGP_SetOutSpecSoundSampleSize AEGP_GetOutSpecSoundChannels "
     "AEGP_SetOutSpecSoundChannels AEGP_GetOutSpecIsStill AEGP_GetOutSpecPosterTime AEGP_GetOutSpecStartFrame "
     "AEGP_GetOutSpecPullDown AEGP_GetOutSpecIsMissing AEGP_GetOutSpecShouldEmbedICCProfile "
     "AEGP_GetNewOutSpecColorProfile AEGP_GetOutSpecOutputModule"},
    {"AEGP File Import Manager Suite", 4,
     "AEGP_RegisterImportFlavor AEGP_RegisterImportFlavorFileTypes AEGP_RegisterImportFlavorImportCallbacks "
     "AEGP_SetImportedItem AEGP_FileSequenceImportOptionsFromFIMImportOptions"},
    {"AEGP File Import Manager Suite", 3,
     "AEGP_RegisterImportFlavor AEGP_RegisterImportFlavorFileTypes AEGP_RegisterImportFlavorImportCallbacks "
     "AEGP_SetImportedItem"},
    {"AEGP Persistent Data Suite", 4,
     "AEGP_GetApplicationBlob AEGP_GetNumSections AEGP_GetSectionKeyByIndex AEGP_DoesKeyExist AEGP_GetNumKeys "
     "AEGP_GetValueKeyByIndex AEGP_GetDataHandle AEGP_GetData AEGP_GetString AEGP_GetLong AEGP_GetFpLong "
     "AEGP_GetTime AEGP_GetARGB AEGP_SetDataHandle AEGP_SetData AEGP_SetString AEGP_SetLong AEGP_SetFpLong "
     "AEGP_SetTime AEGP_SetARGB AEGP_DeleteEntry AEGP_GetPrefsDirectory"},
    {"AEGP Persistent Data Suite", 3,
     "AEGP_GetApplicationBlob AEGP_GetNumSections AEGP_GetSectionKeyByIndex AEGP_DoesKeyExist AEGP_GetNumKeys "
     "AEGP_GetValueKeyByIndex AEGP_GetDataHandle AEGP_GetData AEGP_GetString AEGP_GetLong AEGP_GetFpLong "
     "AEGP_SetDataHandle AEGP_SetData AEGP_SetString AEGP_SetLong AEGP_SetFpLong AEGP_DeleteEntry "
     "AEGP_GetPrefsDirectory"},
    {"AEGP Collection Suite", 2,
     "AEGP_NewCollection AEGP_DisposeCollection AEGP_GetCollectionNumItems AEGP_GetCollectionItemByIndex "
     "AEGP_CollectionPushBack AEGP_CollectionErase"},
    {"AEGP Collection Suite", 1,
     "AEGP_NewCollection AEGP_DisposeCollection AEGP_GetCollectionNumItems AEGP_GetCollectionItemByIndex "
     "AEGP_CollectionPushBack AEGP_CollectionErase"},
    {"AEGP World Suite", 3,
     "AEGP_New AEGP_Dispose AEGP_GetType AEGP_GetSize AEGP_GetRowBytes AEGP_GetBaseAddr8 AEGP_GetBaseAddr16 "
     "AEGP_GetBaseAddr32 AEGP_FillOutPFEffectWorld AEGP_FastBlur AEGP_NewPlatformWorld AEGP_DisposePlatformWorld "
     "AEGP_NewReferenceFromPlatformWorld"},
    {"AEGP World Suite", 2,
     "AEGP_New AEGP_Dispose AEGP_GetType AEGP_GetSize AEGP_GetRowBytes AEGP_GetBaseAddr8 AEGP_GetBaseAddr16 "
     "AEGP_FillOutPFEffectWorld AEGP_FastBlur AEGP_NewPlatformWorld AEGP_DisposePlatformWorld "
     "AEGP_NewReferenceFromPlatformWorld"},
    {"AEGP World Suite", 1,
     "AEGP_New AEGP_Dispose AEGP_GetType AEGP_GetSize AEGP_GetRowBytes AEGP_GetBaseAddr8 AEGP_GetBaseAddr16 "
     "AEGP_FillOutPFEffectWorld AEGP_FastBlur"},
    {"AEGP Render Options Suite", 4,
     "AEGP_NewFromItem AEGP_Duplicate AEGP_Dispose AEGP_SetTime AEGP_GetTime AEGP_SetTimeStep AEGP_GetTimeStep "
     "AEGP_SetFieldRender AEGP_GetFieldRender AEGP_SetWorldType AEGP_GetWorldType AEGP_SetDownsampleFactor "
     "AEGP_GetDownsampleFactor AEGP_SetRegionOfInterest AEGP_GetRegionOfInterest AEGP_SetMatteMode "
     "AEGP_GetMatteMode AEGP_SetChannelOrder AEGP_GetChannelOrder AEGP_GetRenderGuideLayers "
     "AEGP_SetRenderGuideLayers AEGP_GetRenderQuality AEGP_SetRenderQuality"},
    {"AEGP Render Options Suite", 3,
     "AEGP_NewFromItem AEGP_Duplicate AEGP_Dispose AEGP_SetTime AEGP_GetTime AEGP_SetTimeStep AEGP_GetTimeStep "
     "AEGP_SetFieldRender AEGP_GetFieldRender AEGP_SetWorldType AEGP_GetWorldType AEGP_SetDownsampleFactor "
     "AEGP_GetDownsampleFactor AEGP_SetRegionOfInterest AEGP_GetRegionOfInterest AEGP_SetMatteMode "
     "AEGP_GetMatteMode AEGP_SetChannelOrder AEGP_GetChannelOrder AEGP_GetRenderGuideLayers "
     "AEGP_SetRenderGuideLayers"},
    {"AEGP Render Options Suite", 2,
     "AEGP_NewFromItem AEGP_Duplicate AEGP_Dispose AEGP_SetTime AEGP_GetTime AEGP_SetTimeStep AEGP_GetTimeStep "
     "AEGP_SetFieldRender AEGP_GetFieldRender AEGP_SetWorldType AEGP_GetWorldType AEGP_SetDownsampleFactor "
     "AEGP_GetDownsampleFactor AEGP_SetRegionOfInterest AEGP_GetRegionOfInterest AEGP_SetMatteMode "
     "AEGP_GetMatteMode AEGP_SetChannelOrder AEGP_GetChannelOrder"},
    {"AEGP Render Options Suite", 1,
     "AEGP_NewFromItem AEGP_Duplicate AEGP_Dispose AEGP_SetTime AEGP_GetTime AEGP_SetTimeStep AEGP_GetTimeStep "
     "AEGP_SetFieldRender AEGP_GetFieldRender AEGP_SetWorldType AEGP_GetWorldType AEGP_SetDownsampleFactor "
     "AEGP_GetDownsampleFactor AEGP_SetRegionOfInterest AEGP_GetRegionOfInterest AEGP_SetMatteMode "
     "AEGP_GetMatteMode"},
    {"AEGP Layer Render Options Suite", 2,
     "AEGP_NewFromLayer AEGP_NewFromUpstreamOfEffect AEGP_NewFromDownstreamOfEffect AEGP_Duplicate AEGP_Dispose "
     "AEGP_SetTime AEGP_GetTime AEGP_SetTimeStep AEGP_GetTimeStep AEGP_SetWorldType AEGP_GetWorldType "
     "AEGP_SetDownsampleFactor AEGP_GetDownsampleFactor AEGP_SetMatteMode AEGP_GetMatteMode"},
    {"AEGP Layer Render Options Suite", 1,
     "AEGP_NewFromLayer AEGP_NewFromUpstreamOfEffect AEGP_Duplicate AEGP_Dispose AEGP_SetTime AEGP_GetTime "
     "AEGP_SetTimeStep AEGP_GetTimeStep AEGP_SetWorldType AEGP_GetWorldType AEGP_SetDownsampleFactor "
     "AEGP_GetDownsampleFactor AEGP_SetMatteMode AEGP_GetMatteMode"},
    {"AEGP Render Suite", 8,
     "AEGP_RenderAndCheckoutFrame AEGP_RenderAndCheckoutLayerFrame AEGP_RenderAndCheckoutLayerFrame_Async "
     "AEGP_CancelAsyncRequest AEGP_CheckinFrame AEGP_GetReceiptWorld AEGP_GetRenderedRegion "
     "AEGP_IsRenderedFrameSufficient AEGP_RenderNewItemSoundData AEGP_GetCurrentTimestamp "
     "AEGP_HasItemChangedSinceTimestamp AEGP_IsItemWorthwhileToRender AEGP_CheckinRenderedFrame AEGP_GetReceiptGuid"},
    {"AEGP Render Suite", 1,
     "AEGP_RenderAndCheckoutFrame AEGP_CheckinFrame AEGP_GetReceiptWorld AEGP_GetRenderedRegion "
     "AEGP_IsRenderedFrameSufficient AEGP_RenderNewItemSoundData"},
    {"AEGP Render Suite", 2,
     "AEGP_RenderAndCheckoutFrame AEGP_CheckinFrame AEGP_GetReceiptWorld AEGP_GetRenderedRegion "
     "AEGP_IsRenderedFrameSufficient AEGP_RenderNewItemSoundData AEGP_GetCurrentTimestamp "
     "AEGP_HasItemChangedSinceTimestamp AEGP_IsItemWorthwhileToRender AEGP_CheckinRenderedFrame"},
    {"AEGP Render Suite", 3,
     "AEGP_RenderAndCheckoutFrame AEGP_CheckinFrame AEGP_GetReceiptWorld AEGP_GetRenderedRegion "
     "AEGP_IsRenderedFrameSufficient AEGP_RenderNewItemSoundData AEGP_GetCurrentTimestamp "
     "AEGP_HasItemChangedSinceTimestamp AEGP_IsItemWorthwhileToRender AEGP_CheckinRenderedFrame AEGP_GetReceiptGuid"},
    {"AEGP Render Suite", 5,
     "AEGP_RenderAndCheckoutFrame AEGP_RenderAndCheckoutLayerFrame AEGP_CheckinFrame AEGP_GetReceiptWorld "
     "AEGP_GetRenderedRegion AEGP_IsRenderedFrameSufficient AEGP_RenderNewItemSoundData AEGP_GetCurrentTimestamp "
     "AEGP_HasItemChangedSinceTimestamp AEGP_IsItemWorthwhileToRender AEGP_CheckinRenderedFrame AEGP_GetReceiptGuid"},
    {"AEGP Render Asyc Manager Suite", 1,
     "AEGP_CheckoutOrRender_ItemFrame_AsyncManager AEGP_CheckoutOrRender_LayerFrame_AsyncManager"},
    {"AEGP Tracker Suite", 1,
     "AEGP_GetNumFeatures AEGP_GetFeatureRegionByIndex AEGP_GetSearchRegionByIndex AEGP_GetFeatureWorldByIndex "
     "AEGP_GetFrameWorld AEGP_GetTrackerSourceDimensions AEGP_SetFeatureRegionByIndex AEGP_SetAccuracyByIndex "
     "AEGP_ShouldTrackFeature"},
    {"AEGP Tracker Utility Suite", 1,
     "AEGP_HasUserCancelled AEGP_GetTrackerFromTrackerInstance AEGP_GetTrackerInstanceFromTrackingContext "
     "AEGP_GetGlobalData AEGP_GetInstanceData AEGP_GetTrackData"},
    {"AEGP RenderQueue Monitor Suite", 1,
     "AEGP_RegisterListener AEGP_DeregisterListener AEGP_GetProjectName AEGP_GetAppVersion AEGP_GetNumJobItems "
     "AEGP_GetJobItemID AEGP_GetNumJobItemRenderSettings AEGP_GetJobItemRenderSetting "
     "AEGP_GetNumJobItemOutputModules AEGP_GetNumJobItemOutputModuleSettings AEGP_GetJobItemOutputModuleSetting "
     "AEGP_GetNumJobItemOutputModuleWarnings AEGP_GetJobItemOutputModuleWarning AEGP_GetNumJobItemFrameProperties "
     "AEGP_GetJobItemFrameProperty AEGP_GetNumJobItemOutputModuleProperties AEGP_GetJobItemOutputModuleProperty "
     "AEGP_GetJobItemFrameThumbnail"},
    {"PF Effect Sequence Data Suite", 1,
     "PF_GetConstSequenceData"},
    {"AEGP Compute Cache", 1,
     "AEGP_ClassRegister AEGP_ClassUnregister AEGP_ComputeIfNeededAndCheckout AEGP_CheckoutCached "
     "AEGP_GetReceiptComputeValue AEGP_CheckinComputeReceipt"},
    {"AEGP Hash Suite", 1,
     "AEGP_CreateHashFromPtr AEGP_HashMixInPtr"},
    {"PF Background Frame Suite", 1,
     "AddSupportedBackgroundTransferMode GetBackgroundFrame"},
    {"PF Utility Suite", 4,
     "GetFilterInstanceID GetMediaTimecode GetClipSpeed GetClipDuration GetClipStart GetUnscaledClipDuration "
     "GetUnscaledClipStart GetTrackItemStart GetMediaFieldType GetMediaFrameRate GetContainingTimelineID "
     "GetClipName EffectWantsCheckedOutFramesToMatchRenderPixelFormat"},
    {"PF Utility Suite", 9,
     "GetFilterInstanceID GetMediaTimecode GetClipSpeed GetClipDuration GetClipStart GetUnscaledClipDuration "
     "GetUnscaledClipStart GetTrackItemStart GetMediaFieldType GetMediaFrameRate GetContainingTimelineID "
     "GetClipName EffectWantsCheckedOutFramesToMatchRenderPixelFormat EffectDependsOnClipName "
     "SetEffectInstanceName GetFileName GetOriginalClipFrameRate GetSourceTrackMediaTimecode "
     "GetSourceTrackClipName GetSourceTrackFileName EffectDependsOnClipName2 GetMediaTimecode2 "
     "GetSourceTrackMediaTimecode2 GetSourceTrackClipName2 GetSourceTrackFileName2 GetCommentString "
     "GetLogNoteString GetCameraRollString GetClientMetadataString GetDailyRollString GetDescriptionString "
     "GetLabRollString GetSceneString GetShotString GetTapeNameString GetVideoCodecString GetGoodMetadataString "
     "GetSoundRollString GetSequenceTime GetSoundTimecode GetOriginalClipFrameRateForSourceTrack "
     "GetMediaFrameRateForSourceTrack GetSourceTrackMediaActualStartTime IsSourceTrackMediaTrimmed IsMediaTrimmed "
     "IsTrackEmpty IsTrackItemEffectAppliedToSynthetic"},
    {"PF Source Settings Suite", 1,
     "PerformSourceSettingsCommand"},
    {"PF Transition Suite", 1,
     "RegisterTransitionInputParam RegisterTransitionStartParam RegisterTransitionEndParam"},
    {"PF Transition Suite", 2,
     "RegisterTransitionInputParam RegisterTransitionStartParam RegisterTransitionEndParam"},
    {"DRAWBOT Draw Suite", 1,
     "GetSupplier GetSurface"},
    {"DRAWBOT Supplier Suite", 1,
     "NewPen NewBrush SupportsText GetDefaultFontSize NewDefaultFont NewImageFromBuffer NewPath "
     "SupportsPixelLayoutBGRA PrefersPixelLayoutBGRA SupportsPixelLayoutARGB PrefersPixelLayoutARGB RetainObject "
     "ReleaseObject"},
    {"DRAWBOT Surface Suite", 1,
     "PushStateStack PopStateStack PaintRect FillPath StrokePath Clip GetClipBounds IsWithinClipBounds Transform "
     "DrawString DrawImage SetInterpolationPolicy GetInterpolationPolicy SetAntiAliasPolicy GetAntiAliasPolicy "
     "Flush GetTransformToScreenScale"},
    {"DRAWBOT Path Suite", 1,
     "MoveTo LineTo BezierTo AddRect AddArc Close"},
    {"DRAWBOT Pen Suite", 1,
     "SetDashPattern"},
    {"DRAWBOT Image Suite", 1,
     "SetScaleFactor"},
};
const int kSuiteCount = int(sizeof kSuites / sizeof kSuites[0]);

}  // namespace host
