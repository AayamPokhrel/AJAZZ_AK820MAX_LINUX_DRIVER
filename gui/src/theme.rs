use ajazz_rgb::color::Color;
use egui::{vec2, Color32, Context, FontId, Frame, Rect, RichText, Sense, Stroke, Ui};

pub const BACK: Color32 = Color32::from_rgb(22, 22, 24);
pub const PANEL: Color32 = Color32::from_rgb(34, 34, 36);
pub const WELL: Color32 = Color32::from_rgb(47, 47, 50);
pub const LINE: Color32 = Color32::from_rgb(62, 62, 65);
pub const MUTED: Color32 = Color32::from_rgb(180, 180, 187);
pub const TEXT: Color32 = Color32::from_rgb(247, 247, 249);
pub const ERROR: Color32 = Color32::from_rgb(255, 154, 148);

pub fn setup_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/NotoSans.ttf")),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "noto".into());
    // Latin semibold instance of the bundled Noto Sans; OFL is embedded in the font.
    fonts.font_data.insert(
        "semibold".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/StudioSemibold.ttf")),
    );
    fonts.families.insert(
        egui::FontFamily::Name("semibold".into()),
        vec!["semibold".into(), "noto".into()],
    );
    for file in [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(file) {
            fonts
                .font_data
                .insert("cjk".into(), egui::FontData::from_owned(bytes));
            for family in fonts.families.values_mut() {
                family.push("cjk".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = BACK;
    v.window_fill = PANEL;
    v.extreme_bg_color = BACK;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.selection.bg_fill = Color32::from_gray(84);
    v.selection.stroke = Stroke::new(1.5_f32, TEXT);
    for (widget, fill) in [
        (&mut v.widgets.noninteractive, PANEL),
        (&mut v.widgets.inactive, WELL),
        (&mut v.widgets.hovered, Color32::from_gray(68)),
        (&mut v.widgets.active, Color32::from_gray(89)),
        (&mut v.widgets.open, Color32::from_gray(68)),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke = Stroke::new(1.4_f32, TEXT);
        widget.bg_stroke = Stroke::NONE;
        widget.rounding = 8.0.into();
        widget.expansion = 0.;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MUTED);
    style.spacing.slider_rail_height = 5.;
    style.spacing.item_spacing = vec2(8., 10.);
    style.spacing.button_padding = vec2(12., 6.);
    style.spacing.interact_size = vec2(36., 32.);
    style.spacing.combo_height = 350.;
    for (role, size) in [
        (egui::TextStyle::Body, 14.),
        (egui::TextStyle::Button, 14.),
        (egui::TextStyle::Small, 12.),
        (egui::TextStyle::Heading, 22.),
    ] {
        style.text_styles.insert(role, FontId::proportional(size));
    }
    ctx.set_style(style);
}

#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub x: f32,
    velocity: f32,
}
impl Spring {
    pub fn settled(x: f32) -> Self {
        Self { x, velocity: 0. }
    }
    // Exact critically damped solution. Retarget without discarding velocity.
    pub fn step(&mut self, target: f32, dt: f32) {
        let offset = self.x - target;
        let c = self.velocity + 25. * offset;
        let decay = (-25. * dt).exp();
        self.x = target + (offset + c * dt) * decay;
        self.velocity = (self.velocity - 25. * c * dt) * decay;
    }
}
pub fn reduce_motion(ctx: &Context, reduce: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("reduce_motion"), reduce));
}
fn animated(ui: &Ui, id: egui::Id, target: f32) -> f32 {
    let ctx = ui.ctx();
    let dt = ctx.input(|i| i.stable_dt.min(0.1));
    let mut spring = ctx.data(|d| d.get_temp::<Spring>(id)).unwrap_or(Spring {
        x: target,
        velocity: 0.,
    });
    spring.step(target, dt);
    if ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::new("reduce_motion"))
            .unwrap_or(false)
    }) || ((spring.x - target).abs() < 0.001 && spring.velocity.abs() < 0.01)
    {
        spring = Spring {
            x: target,
            velocity: 0.,
        };
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, spring));
    spring.x
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn title(ui: &mut Ui, label: &str) {
    let label = tr(label);
    ui.label(RichText::new(label).font(semibold(21.)));
    ui.add_space(4.);
}
pub fn caption(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(tr(&label.into())).color(MUTED).size(13.));
}
pub fn divider(ui: &mut Ui) {
    ui.add_space(4.);
    ui.separator();
    ui.add_space(4.);
}
pub fn action(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let label = tr(label);
    let mut button =
        egui::Button::new(RichText::new(label).font(semibold(14.)).color(if primary {
            BACK
        } else {
            TEXT
        }))
        .rounding(12.);
    if primary {
        button = button.fill(TEXT);
    }
    ui.add_sized([ui.available_width(), 38.], button).clicked()
}
pub fn notice(ui: &mut Ui, msg: &Option<(String, bool)>) {
    if let Some((s, ok)) = msg {
        ui.label(
            RichText::new(s)
                .size(13.)
                .color(if *ok { MUTED } else { ERROR }),
        );
    }
}

pub fn segment<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let tab = id == "navigation";
    let h = if tab { 40. } else { 34. };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let id = ui.make_persistent_id(id);
    let w = (rect.width() - 6.) / options.len() as f32;
    let cell = |i: f32| Rect::from_min_size(rect.min + vec2(3. + w * i, 3.), vec2(w, h - 6.));
    let old = *value;
    let p = ui.painter();
    let r = if tab { h / 2. } else { 10. };
    p.rect_filled(rect, r, if tab { PANEL } else { BACK });
    let highlight = p.add(egui::Shape::Noop);
    for (i, &(v, name)) in options.iter().enumerate() {
        let area = cell(i as f32);
        let response = ui
            .interact(area, id.with(i), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                v == *value,
                name,
            )
        });
        if response.clicked() {
            *value = v;
        }
        if response.has_focus() {
            p.rect_stroke(area, r - 2., Stroke::new(1.0_f32, TEXT));
        }
        if response.hovered() && v != *value {
            p.rect_filled(area, r - 2., Color32::from_white_alpha(15));
        }
        let color = if v == *value || response.hovered() {
            TEXT
        } else {
            MUTED
        };
        p.text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            tr(name),
            if v == *value {
                semibold(if tab { 14. } else { 13. })
            } else {
                FontId::proportional(if tab { 14. } else { 13. })
            },
            color,
        );
    }
    if let Some(index) = options.iter().position(|(v, _)| v == value) {
        let x = animated(ui, id, index as f32);
        p.set(
            highlight,
            egui::Shape::rect_filled(cell(x), r - 2., Color32::from_gray(75)),
        );
    }
    old != *value
}

pub fn toggle(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let label = tr(label);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label)
    });
    let t = animated(ui, response.id.with(label), *on as u8 as f32);
    let p = ui.painter();
    p.text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.),
        TEXT,
    );
    let track = Rect::from_center_size(rect.right_center() - vec2(19., 0.), vec2(38., 22.));
    p.rect_filled(track, 11., Color32::from_gray((78. + 156. * t) as u8));
    p.circle_filled(
        track.left_center() + vec2(11. + 16. * t, 0.),
        8.5,
        if *on { BACK } else { TEXT },
    );
    if response.hovered() || response.has_focus() {
        p.rect_stroke(track.expand(2.), 13., Stroke::new(1.0_f32, MUTED));
    }
    response.clicked()
}

pub fn picker<T: Clone + PartialEq>(
    ui: &mut Ui,
    label: &str,
    current: &mut T,
    entries: &[(T, &str)],
) -> bool {
    let selected = entries
        .iter()
        .find(|(v, _)| v == current)
        .map_or("Custom", |e| e.1);
    let mut changed = false;
    let label_id = ui.label(tr(label)).id;
    ui.add_space(-4.);
    egui::ComboBox::from_id_salt(label)
        .width(ui.available_width())
        .selected_text(tr(selected))
        .show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for (val, name) in entries {
                changed |= ui
                    .selectable_value(current, val.clone(), tr(name))
                    .changed();
            }
        })
        .response
        .labelled_by(label_id);
    changed
}

pub fn slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    step: f64,
) -> bool {
    let heading = ui
        .horizontal(|ui| {
            let r = ui.label(tr(label));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let s = if step >= 1. {
                    format!("{:.0}", value.to_f64())
                } else {
                    format!("{:.2}", value.to_f64())
                };
                caption(ui, s);
            });
            r.id
        })
        .inner;
    ui.add_space(-8.);
    let low = range.start().to_f64();
    let high = range.end().to_f64();
    // Keep native drag, focus and keyboard handling. Draw a slim track with a distinct thumb.
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = 24.;
            ui.set_opacity(0.);
            ui.add(
                egui::Slider::new(value, range)
                    .step_by(step)
                    .show_value(false),
            )
            .labelled_by(heading)
        })
        .inner;
    let p = ui.painter();
    let track = Rect::from_center_size(
        response.rect.center(),
        vec2(response.rect.width() - 20., 5.),
    );
    let t = ((value.to_f64() - low) / (high - low)).clamp(0., 1.) as f32;
    let center = track.lerp_inside(vec2(t, 0.5));
    p.rect_filled(track, 3., Color32::from_gray(79));
    let mut fill = track;
    fill.max.x = center.x;
    p.rect_filled(fill, 3., MUTED);
    if step == 1. {
        for i in 1..(high - low) as usize {
            p.circle_filled(
                track.lerp_inside(vec2(i as f32 / (high - low) as f32, 0.5)),
                1.3,
                BACK,
            );
        }
    }
    let active = response.hovered() || response.dragged();
    let thumb = Rect::from_center_size(center, vec2(if active { 15. } else { 12. }, 21.));
    p.rect(thumb, 6., TEXT, Stroke::new(1.0_f32, PANEL));
    if response.has_focus() {
        p.rect_stroke(thumb.expand(2.), 8., Stroke::new(1.0_f32, TEXT));
    }
    response.changed()
}

pub fn color_well(ui: &mut Ui, color: &mut Color) -> bool {
    let mut bytes = [color.r, color.g, color.b];
    if ui.color_edit_button_srgb(&mut bytes).changed() {
        *color = Color::new(bytes[0], bytes[1], bytes[2]);
        true
    } else {
        false
    }
}
pub fn inset(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::none()
        .fill(WELL)
        .inner_margin(14.)
        .rounding(13.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui)
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_preserves_velocity_when_target_reverses_and_settles() {
        let mut spring = Spring::settled(0.);
        spring.step(1., 0.03);
        let x = spring.x;
        spring.step(0., 0.001);
        assert!(spring.x > x);
        for _ in 0..60 {
            spring.step(0., 1. / 60.);
        }
        assert!(spring.x.abs() < 0.001);
    }

    #[test]
    fn toolbar_and_slider_respond_to_pointer_input() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        let mut choice = 0;
        let mut value = 1u8;
        let mut render = |events| {
            let mut positions = [egui::Pos2::ZERO; 2];
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(420., 240.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        segment(
                            ui,
                            "navigation",
                            &mut choice,
                            &[(0, "Lighting"), (1, "Audio")],
                        );
                        positions[0] = ui.available_rect_before_wrap().right_top() - vec2(44., 30.);
                        slider(ui, "Brightness", &mut value, 1..=5, 1.);
                        positions[1] = ui.available_rect_before_wrap().right_top() - vec2(11., 22.);
                    });
                },
            );
            positions
        };
        for pos in render(vec![]) {
            for pressed in [true, false] {
                render(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
        assert_eq!(choice, 1);
        assert_eq!(value, 5);
    }
}

static CHINESE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_chinese(enabled: bool) {
    CHINESE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}
pub fn tr(s: &str) -> &str {
    if !CHINESE.load(std::sync::atomic::Ordering::Relaxed) {
        return s;
    }
    match s {
        "Lighting" => "灯光",
        "Audio" => "音频",
        "Paint" => "绘制",
        "Keys" => "按键",
        "Device" => "设备",
        "Keyboard" => "键盘",
        "Device path" => "设备路径",
        "Built-in" => "内置",
        "Typing" => "打字",
        "Effect" => "灯效",
        "Static" => "常亮",
        "Breathing" => "呼吸",
        "Spectrum" => "幻彩",
        "Windmill" => "风车",
        "Sine wave" => "正弦波",
        "Waterfall" => "瀑布",
        "Storm" => "风暴",
        "Raindrops" => "雨滴",
        "Ripple" => "涟漪",
        "Blossom" => "绽放",
        "Key reactive" => "按键响应",
        "Twinkle" => "星光",
        "Flash away" => "闪烁",
        "Kaleidoscope" => "万花筒",
        "Scroll" => "扫描",
        "Neon stream" => "霓虹流光",
        "Retro snake" => "贪吃蛇",
        "Off" => "关闭",
        "Rainbow" => "彩虹",
        "Solid" => "单色",
        "Speed" => "速度",
        "Brightness" => "亮度",
        "Color" => "颜色",
        "Apply to Keyboard" => "应用到键盘",
        "Lighting preview" => "灯效预览",
        "Press any key to preview" => "按任意键预览",
        "Pause Preview" => "暂停预览",
        "Resume Preview" => "继续预览",
        "Connection" => "连接",
        "Automatic" => "自动",
        "Refresh" => "刷新",
        "Bluetooth" => "蓝牙",
        "2.4 GHz wireless" => "2.4GHz无线",
        "Wireless sleep" => "无线休眠",
        "Never" => "从不",
        "Power" => "电源",
        "Driver" => "驱动",
        "Hardware ID" => "硬件编号",
        "Protocol" => "协议",
        "Firmware" => "固件版本",
        "Battery" => "电量",
        "State" => "状态",
        "Reduce Motion" => "减少动态效果",
        "Start daemon at login" => "登录时启动后台服务",
        "Close to system tray" => "关闭时最小化到托盘",
        "Language" => "语言",
        "Check for updates at launch" => "启动时检查更新",
        "Check for updates" => "检查更新",
        "Releases" => "发布版本",
        "Exit Studio" => "退出程序",
        "Assignments" => "按键设置",
        "Macros" => "宏",
        "Profiles" => "配置文件",
        "Onboard paint" => "板载灯光",
        "Default" => "默认",
        "Tap" => "轻触",
        "Read keyboard" => "读取键盘",
        "Show onboard colors" => "显示板载灯光",
        "Restore Fn 1 defaults" => "恢复Fn1默认设置",
        "Review changes" => "查看更改",
        "Apply to keyboard" => "写入键盘",
        "Timing" => "时间设置",
        "Debounce (ms)" => "消抖（毫秒）",
        "Reset selected layer" => "重置当前层",
        "Load factory defaults" => "加载出厂设置",
        "Discard changes" => "放弃更改",
        "Reset key" => "重置按键",
        "New macro" => "新建宏",
        "Duplicate" => "复制",
        "Delete" => "删除",
        "Rename" => "重命名",
        "Record keys" => "开始录制",
        "Stop recording" => "停止录制",
        "Insert key pair" => "插入按键",
        "Insert click" => "插入点击",
        "Earlier" => "前移",
        "Later" => "后移",
        "Remove" => "移除",
        "Save as new" => "另存为",
        "Copy" => "复制",
        "Load" => "加载",
        "Import profile" => "导入配置",
        "Export draft" => "导出配置",
        "Import macro" => "导入宏",
        "Export selected macro" => "导出所选宏",
        "Assignment" => "按键功能",
        "Send key" => "发送按键",
        "Key combination" => "组合键",
        "Multimedia" => "多媒体",
        "Mouse" => "鼠标",
        "Commands" => "命令",
        "Macro" => "宏",
        "Disable" => "禁用",
        "Send" => "发送",
        "Repeat" => "重复",
        "Press" => "按下",
        "Release" => "释放",
        "Cycle count" => "循环次数",
        "While held" => "按住时循环",
        "Until another key" => "按其他键停止",
        "Cycles" => "次数",
        "Source" => "来源",
        "Keyboard style" => "键盘样式",
        "Fullscreen graphic" => "全屏图形",
        "Sensitivity" => "灵敏度",
        "Noise gate" => "噪声阈值",
        "Decay speed" => "衰减速度",
        "Hold peaks" => "峰值保持",
        "Frame rate" => "帧率",
        "Advanced" => "高级",
        "Start Visualizer" => "开始可视化",
        "Stop Visualizer" => "停止可视化",
        "Equalizer" => "均衡器",
        "Bass pulse" => "低音脉冲",
        "Ripple wave" => "波纹",
        "Matrix rain" => "矩阵雨",
        "Energy burst" => "能量爆发",
        "Snow flurry" => "飞雪",
        "Voice field" => "人声",
        "Flowing stream" => "流水",
        "Bouncing pearls" => "跳动珍珠",
        "Mountain peaks" => "山峰",
        "Acoustic Chladni" => "声学克拉尼",
        "Ripple tank" => "水波干涉",
        "Magnetic aurora" => "磁极极光",
        "Live waveform" => "实时波形",
        "Beat sonar" => "节拍声呐",
        "Neural synapse" => "神经突触",
        "Solid color" => "纯色",
        "Random" => "随机",
        "Cancel" => "取消",
        "Confirm" => "确认",
        "Save" => "保存",
        "Gradient" => "渐变",
        "Brush" => "画笔",
        "Preview" => "预览",
        "Deselect" => "取消选择",
        "All" => "全部",
        "Live preview" => "实时预览",
        "Direction" => "方向",
        "Horizontal" => "水平",
        "Vertical" => "垂直",
        "Radial" => "径向",
        "Diagonal" => "对角",
        "None" => "无",
        "Save color"=>"保存颜色",
        "Remove saved color"=>"移除已保存的颜色",
        "Preview macro"=>"预览宏",
        "Stop preview"=>"停止预览",
        "Name"=>"名称",
        "Folder"=>"文件夹",
        "Button"=>"按钮",
        "Key"=>"按键",
        "First key"=>"第一个键",
        "Second key"=>"第二个键",
        "Reset"=>"重置",
        "Pending changes"=>"待写入的更改",
        "Knob press"=>"旋钮按下",
        "Exit"=>"退出",
        "Play / pause"=>"播放或暂停",
        "Stop"=>"停止",
        "Previous"=>"上一首",
        "Next"=>"下一首",
        "Volume up"=>"音量加",
        "Volume down"=>"音量减",
        "Mute"=>"静音",
        "Scroll up"=>"向上滚动",
        "Scroll down"=>"向下滚动",
        "Left click"=>"左键",
        "Right click"=>"右键",
        "Middle click"=>"中键",
        "Double click"=>"双击",
        "Forward"=>"前进",
        "Back"=>"后退",
        "Close window"=>"关闭窗口",
        "Lock computer"=>"锁定计算机",
        "Run"=>"运行",
        "Show desktop"=>"显示桌面",
        "Zoom in"=>"放大",
        "Zoom out"=>"缩小",
        "Task manager"=>"任务管理器",
        "Undo"=>"撤销",
        "Lock Windows key"=>"锁定Win键",
        "Lock keyboard"=>"锁定键盘",
        "Delay after event"=>"事件延迟",
        "Move X"=>"横向移动",
        "Move Y"=>"纵向移动",
        "Wheel"=>"滚轮",
        "Import from Paint"=>"从绘制导入",
        "Copy to Paint"=>"复制到绘制",
        "Default gaming layout"=>"默认游戏布局",
        "Automatic backups"=>"自动备份",
        "Profile name"=>"配置名称",
        "Keyboard data verified."=>"已验证键盘数据。",
        "Changes stay in the editor until applied over USB."=>"通过USB应用后才会写入键盘。",
        "Select a key or the knob. Blue marks custom assignments."=>"选择按键或旋钮。蓝色表示自定义按键。",
        "Restore Fn 1 to edit this layer."=>"恢复Fn1后可编辑此层。",
        "An older sleep setting replaced the Fn layer. Restore the vendor defaults, then review and apply."=>"旧版休眠设置覆盖了Fn层。请恢复默认值，检查后再写入。",
        "30 seconds"=>"30秒",
        "1 minute"=>"1分钟",
        "90 seconds"=>"90秒",
        "2 minutes"=>"2分钟",
        "3 minutes"=>"3分钟",
        "4 minutes"=>"4分钟",
        "5 minutes"=>"5分钟",
        "10 minutes"=>"10分钟",
        "15 minutes"=>"15分钟",
        "20 minutes"=>"20分钟",
        "30 minutes"=>"30分钟",
        _ => s,
    }
}
