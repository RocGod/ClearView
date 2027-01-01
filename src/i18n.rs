// Interface language: English strings are the keys, Chinese is looked up when selected.
use std::sync::atomic::{AtomicBool, Ordering};

static ZH: AtomicBool = AtomicBool::new(false);

pub fn set_chinese(on: bool) {
    ZH.store(on, Ordering::Relaxed);
}

pub fn tr(s: &str) -> &str {
    if !ZH.load(Ordering::Relaxed) {
        return s;
    }
    match s {
        "File" => "文件",
        "Open..." => "打开...",
        "Open" => "打开",
        "Open image" => "打开图片",
        "Check for updates" => "检查更新",
        "Update automatically" => "自动更新",
        "Check for updates now" => "立即检查更新",
        "You are up to date" => "已是最新版本",
        "Update check failed" => "检查更新失败",
        "Update available" => "有可用更新",
        "New version" => "新版本",
        "Update now?" => "现在更新吗？",
        "Update now" => "立即更新",
        "Later" => "稍后",
        "Update download failed" => "更新下载失败",
        "Update failed" => "更新失败",
        "Set as default image viewer" => "设为默认图片查看器",
        "Exit" => "退出",
        "Image" => "图片",
        "Previous" => "上一张",
        "Next" => "下一张",
        "Rotate left" => "向左旋转",
        "Rotate right" => "向右旋转",
        "Flip horizontal" => "水平翻转",
        "Flip vertical" => "垂直翻转",
        "Crop..." => "裁剪...",
        "Save as..." => "另存为...",
        "View" => "查看",
        "Zoom in" => "放大",
        "Zoom out" => "缩小",
        "Actual size (100%)" => "实际大小 (100%)",
        "Manual zoom" => "手动缩放",
        "Fit window" => "适应窗口",
        "Best fit" => "最佳适应",
        "Full screen" => "全屏",
        "Thumbnail strip" => "缩略图栏",
        "Info panel" => "信息面板",
        "Background" => "背景",
        "Theme" => "主题",
        "Accent colour" => "强调色",
        "Violet" => "紫色",
        "Pink" => "粉色",
        "Teal" => "青色",
        "Blue" => "蓝色",
        "Orange" => "橙色",
        "Switch theme" => "切换主题",
        "Language" => "语言",
        "Auto" => "自动",
        "Black" => "黑色",
        "Grey" => "灰色",
        "White" => "白色",
        "System" => "跟随系统",
        "Dark" => "深色",
        "Light" => "浅色",
        "Sort" => "排序",
        "Name" => "名称",
        "Size" => "大小",
        "Date modified" => "修改日期",
        "Date created" => "创建日期",
        "Descending" => "降序",
        "Shuffle" => "随机",
        "Slideshow" => "幻灯片",
        "Start" => "开始",
        "Pause" => "暂停",
        "Interval" => "间隔",
        "Loop" => "循环播放",
        "sec" => "秒",
        "Copy" => "复制",
        "Copy image" => "复制图片",
        "Copy file path" => "复制文件路径",
        "Copy file name" => "复制文件名",
        "Rename..." => "重命名...",
        "Rename" => "重命名",
        "Delete" => "删除",
        "Cancel" => "取消",
        "Apply crop" => "应用裁剪",
        "Show in folder" => "在文件夹中显示",
        "Properties" => "属性",
        "Print..." => "打印...",
        "Set as desktop wallpaper" => "设为桌面壁纸",
        "Move to the Recycle Bin?" => "移到回收站？",
        "of" => "/",
        "Info" => "信息",
        "Folder" => "文件夹",
        "Modified" => "修改时间",
        "Dimensions" => "尺寸",
        "Frames" => "帧数",
        "Camera" => "相机",
        "Lens" => "镜头",
        "Taken" => "拍摄时间",
        "Exposure" => "曝光",
        "Aperture" => "光圈",
        "ISO" => "ISO",
        "Focal length" => "焦距",
        "No image open" => "未打开图片",
        "Downloading update..." => "正在下载更新...",
        "Install update" => "安装更新",
        "Drop an image here, or open one to start." => "将图片拖到这里，或点击打开。",
        "Left/Right browse   +/- zoom   F fit   R rotate   Space slideshow   F11 full screen" => "左/右 浏览   +/- 缩放   F 适应   R 旋转   空格 幻灯片   F11 全屏",
        "No images found" => "未找到图片",
        "Image copied" => "图片已复制",
        "Saved" => "已保存",
        "Could not open" => "无法打开",
        "Could not delete" => "无法删除",
        "Could not save" => "无法保存",
        "Rename failed" => "重命名失败",
        "Name is empty or already exists" => "名称为空或已存在",
        "Drag to select the area, Enter to apply, Esc to cancel" => "拖动选择区域，Enter 应用，Esc 取消",
        "Open (Ctrl+O)" => "打开 (Ctrl+O)",
        "Previous (Left)" => "上一张 (←)",
        "Next (Right)" => "下一张 (→)",
        "Zoom out (-)" => "缩小 (-)",
        "Zoom in (+)" => "放大 (+)",
        "Actual size (0)" => "实际大小 (0)",
        "Fit window (F)" => "适应窗口 (F)",
        "Rotate left (Shift+R)" => "向左旋转 (Shift+R)",
        "Rotate right (R)" => "向右旋转 (R)",
        "Copy image (Ctrl+C)" => "复制图片 (Ctrl+C)",
        "Delete (Del)" => "删除 (Del)",
        "Slideshow (Space)" => "幻灯片 (空格)",
        "Full screen (F11)" => "全屏 (F11)",
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_falls_back() {
        set_chinese(true);
        assert_eq!(tr("File"), "文件");
        assert_eq!(tr("not in the table"), "not in the table");
        set_chinese(false);
        assert_eq!(tr("File"), "File");
    }
}
