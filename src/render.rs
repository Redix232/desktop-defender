use crate::game::{
    BuildKind, Game, ICON_SIZE, RIFT_MAX_HEALTH, TOWER_HEIGHT, TOWER_WIDTH, Vec2, VirusKind,
    WALL_HEIGHT, WALL_WIDTH,
};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use std::{ffi::c_void, mem::size_of, ptr::null_mut, sync::OnceLock};
use windows_sys::Win32::{
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, SelectObject,
    },
    Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
    UI::{
        Shell::{
            SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
        },
        WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx},
    },
};

pub struct Canvas<'a> {
    frame: &'a mut [u8],
    width: u32,
    height: u32,
}

struct Sprite {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

static TOWER_SPRITE: OnceLock<Sprite> = OnceLock::new();
static WALL_SPRITE: OnceLock<Sprite> = OnceLock::new();

fn tower_sprite() -> &'static Sprite {
    TOWER_SPRITE.get_or_init(|| {
        shell_icon_sprite("placeholder.txt", FILE_ATTRIBUTE_NORMAL)
            .unwrap_or_else(|| embedded_sprite(include_bytes!("../assets/tower-note.png")))
    })
}

fn wall_sprite() -> &'static Sprite {
    WALL_SPRITE.get_or_init(|| {
        shell_icon_sprite("placeholder", FILE_ATTRIBUTE_DIRECTORY)
            .unwrap_or_else(|| embedded_sprite(include_bytes!("../assets/wall-folder-v2.png")))
    })
}

fn embedded_sprite(bytes: &[u8]) -> Sprite {
    let image = image::load_from_memory(bytes)
        .expect("nie mozna odczytac grafiki")
        .into_rgba8();
    Sprite {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    }
}

fn shell_icon_sprite(name: &str, attributes: u32) -> Option<Sprite> {
    const SIZE: i32 = 64;
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut file_info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            wide.as_ptr(),
            attributes,
            &mut file_info,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
        ) == 0
            || file_info.hIcon.is_null()
        {
            return None;
        }

        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            DestroyIcon(file_info.hIcon);
            return None;
        }
        let bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &bitmap_info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            DestroyIcon(file_info.hIcon);
            DeleteDC(dc);
            return None;
        }
        std::ptr::write_bytes(bits, 0, (SIZE * SIZE * 4) as usize);
        let previous = SelectObject(dc, bitmap);
        let drawn = DrawIconEx(
            dc,
            0,
            0,
            file_info.hIcon,
            SIZE,
            SIZE,
            0,
            null_mut(),
            DI_NORMAL,
        ) != 0;
        let bgra = std::slice::from_raw_parts(bits.cast::<u8>(), (SIZE * SIZE * 4) as usize);
        let mut pixels = Vec::with_capacity(bgra.len());
        for pixel in bgra.as_chunks::<4>().0 {
            let alpha = pixel[3];
            if alpha == 0 {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let restore = |channel: u8| ((channel as u32 * 255 / alpha as u32).min(255)) as u8;
                pixels.extend_from_slice(&[
                    restore(pixel[2]),
                    restore(pixel[1]),
                    restore(pixel[0]),
                    alpha,
                ]);
            }
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyIcon(file_info.hIcon);
        drawn.then_some(Sprite {
            width: SIZE as u32,
            height: SIZE as u32,
            pixels,
        })
    }
}

impl<'a> Canvas<'a> {
    pub fn new(frame: &'a mut [u8], width: u32, height: u32) -> Self {
        Self {
            frame,
            width,
            height,
        }
    }

    pub fn clear(&mut self) {
        self.frame.fill(0);
    }

    fn pixel(&mut self, x: i32, y: i32, color: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let index = (y as usize * self.width as usize + x as usize) * 4;
        // Windows kompozytuje przezroczyste okno w trybie premultiplied alpha.
        // Stosujemy source-over, aby polprzezroczyste efekty nie wycinaly dziur
        // w narysowanych wczesniej sprite'ach.
        let source_alpha = color[3] as u16;
        let inverse_alpha = 255 - source_alpha;
        for (channel, component) in color.iter().take(3).enumerate() {
            let source = *component as u16 * source_alpha / 255;
            let destination = self.frame[index + channel] as u16 * inverse_alpha / 255;
            self.frame[index + channel] = (source + destination).min(255) as u8;
        }
        let destination_alpha = self.frame[index + 3] as u16 * inverse_alpha / 255;
        self.frame[index + 3] = (source_alpha + destination_alpha).min(255) as u8;
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: [u8; 4]) {
        for py in y.max(0)..(y + height).min(self.height as i32) {
            for px in x.max(0)..(x + width).min(self.width as i32) {
                self.pixel(px, py, color);
            }
        }
    }

    fn circle(&mut self, center: Vec2, radius: f32, color: [u8; 4]) {
        let r = radius.ceil() as i32;
        for y in -r..=r {
            for x in -r..=r {
                if (x * x + y * y) as f32 <= radius * radius {
                    self.pixel(center.x as i32 + x, center.y as i32 + y, color);
                }
            }
        }
    }

    fn ring(&mut self, center: Vec2, radius: f32, thickness: f32, color: [u8; 4]) {
        let r = radius.ceil() as i32;
        let inner = (radius - thickness).max(0.0).powi(2);
        let outer = radius.powi(2);
        for y in -r..=r {
            for x in -r..=r {
                let d = (x * x + y * y) as f32;
                if d >= inner && d <= outer {
                    self.pixel(center.x as i32 + x, center.y as i32 + y, color);
                }
            }
        }
    }

    fn line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: [u8; 4]) {
        let distance = from.distance(to).max(1.0);
        let steps = distance.ceil() as i32;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            self.circle(
                Vec2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
                thickness,
                color,
            );
        }
    }

    fn sprite(&mut self, sprite: &Sprite, center: Vec2, width: i32, height: i32, brightness: u8) {
        let left = center.x as i32 - width / 2;
        let top = center.y as i32 - height / 2;
        for y in 0..height {
            for x in 0..width {
                let source_x = (x as u32 * sprite.width / width as u32).min(sprite.width - 1);
                let source_y = (y as u32 * sprite.height / height as u32).min(sprite.height - 1);
                let index = ((source_y * sprite.width + source_x) * 4) as usize;
                let color = [
                    (sprite.pixels[index] as u16 * brightness as u16 / 255) as u8,
                    (sprite.pixels[index + 1] as u16 * brightness as u16 / 255) as u8,
                    (sprite.pixels[index + 2] as u16 * brightness as u16 / 255) as u8,
                    sprite.pixels[index + 3],
                ];
                if color[3] > 4 {
                    self.pixel(left + x, top + y, color);
                }
            }
        }
    }

    fn text(&mut self, text: &str, x: i32, y: i32, scale: i32, color: [u8; 4]) {
        let mut cursor = x;
        for character in text.chars() {
            if let Some(glyph) = BASIC_FONTS.get(character) {
                for (row, bits) in glyph.iter().enumerate() {
                    for column in 0..8 {
                        if bits & (1 << column) != 0 {
                            self.rect(
                                cursor + column * scale,
                                y + row as i32 * scale,
                                scale,
                                scale,
                                color,
                            );
                        }
                    }
                }
            }
            cursor += 9 * scale;
        }
    }
}

fn tower_badge(canvas: &mut Canvas<'_>, center: Vec2, alpha: u8) {
    let badge = Vec2::new(center.x + 14.0, center.y + 14.0);
    canvas.circle(badge, 8.0, [15, 75, 92, alpha]);
    canvas.ring(badge, 7.0, 2.0, [75, 235, 245, alpha]);
    canvas.line(
        Vec2::new(badge.x - 7.0, badge.y),
        Vec2::new(badge.x + 7.0, badge.y),
        1.0,
        [190, 255, 255, alpha],
    );
    canvas.line(
        Vec2::new(badge.x, badge.y - 7.0),
        Vec2::new(badge.x, badge.y + 7.0),
        1.0,
        [190, 255, 255, alpha],
    );
}

fn wall_badge(canvas: &mut Canvas<'_>, center: Vec2, alpha: u8) {
    let x = center.x as i32 + 7;
    let y = center.y as i32 + 7;
    canvas.rect(x, y, 14, 13, [125, 76, 12, alpha]);
    canvas.rect(x + 2, y + 2, 10, 8, [235, 170, 45, alpha]);
    canvas.rect(x + 5, y - 2, 4, 15, [255, 210, 85, alpha]);
}

fn binary_corruption(canvas: &mut Canvas<'_>, center: Vec2, level: f32) {
    let amount = (level.clamp(0.0, 1.0) * 8.0).ceil() as i32;
    for index in 0..amount {
        let x = center.x as i32 - 27 + (index * 13) % 55;
        let y = center.y as i32 - 25 + (index * 19) % 51;
        canvas.text(
            if index % 2 == 0 { "01" } else { "10" },
            x,
            y,
            1,
            [65, 255, 70, 150 + (level * 90.0) as u8],
        );
        canvas.rect(x, y + 8, 10, 2, [35, 210, 55, 190]);
    }
}

pub fn draw(game: &Game, frame: &mut [u8], width: u32, height: u32) {
    let mut canvas = Canvas::new(frame, width, height);
    canvas.clear();

    for icon in &game.icons {
        let x = icon.position.x as i32;
        let y = icon.position.y as i32;
        if icon.infection > 0.0 && icon.integrity > 0.0 {
            let strength = (icon.infection / 100.0).clamp(0.0, 1.0);
            canvas.ring(
                icon.position,
                35.0,
                2.0 + strength * 3.0,
                [80, 255, 55, (80.0 + strength * 120.0) as u8],
            );
            binary_corruption(&mut canvas, icon.position, strength);
        }
        if icon.integrity <= 0.0 {
            binary_corruption(&mut canvas, icon.position, 1.0);
        } else if icon.integrity < 100.0 {
            binary_corruption(
                &mut canvas,
                icon.position,
                1.0 - (icon.integrity / 100.0).clamp(0.0, 1.0),
            );
        }
        if icon.is_tower && icon.integrity > 0.0 {
            let center = Vec2::new(icon.position.x + ICON_SIZE * 0.5, icon.position.y + 17.0);
            canvas.circle(center, 18.0, [8, 55, 68, 235]);
            canvas.ring(center, 18.0, 4.0, [50, 255, 215, 255]);
            canvas.rect(
                center.x as i32 - 4,
                center.y as i32 - 28,
                8,
                18,
                [155, 255, 235, 255],
            );
            canvas.text("TOWER", x + 7, y + 49, 1, [80, 255, 220, 255]);
        }
    }

    for site in &game.build_sites {
        let center = site.position;
        let alpha = (site.progress.clamp(0.0, 1.0) * 255.0) as u8;
        match site.kind {
            BuildKind::Tower => {
                canvas.sprite(tower_sprite(), center, 48, 48, 255);
                tower_badge(&mut canvas, center, alpha);
            }
            BuildKind::Wall => {
                canvas.sprite(wall_sprite(), center, 48, 48, 255);
                wall_badge(&mut canvas, center, alpha);
            }
        }
    }

    for tower in &game.towers {
        let center = tower.position;
        canvas.sprite(
            tower_sprite(),
            center,
            TOWER_WIDTH as i32,
            TOWER_HEIGHT as i32,
            255,
        );
        tower_badge(&mut canvas, center, 255);
        if tower.infection > 0.0 {
            let strength = (tower.infection / 100.0).clamp(0.0, 1.0);
            canvas.ring(
                center,
                31.0,
                2.0 + strength * 3.0,
                [80, 255, 55, (90.0 + strength * 130.0) as u8],
            );
            binary_corruption(&mut canvas, center, strength);
        }
        binary_corruption(
            &mut canvas,
            center,
            1.0 - (tower.integrity / 180.0).clamp(0.0, 1.0),
        );
    }

    for wall in &game.walls {
        canvas.sprite(
            wall_sprite(),
            wall.position,
            WALL_WIDTH as i32,
            WALL_HEIGHT as i32,
            255,
        );
        wall_badge(&mut canvas, wall.position, 255);
        if wall.infection > 0.0 {
            let strength = (wall.infection / 100.0).clamp(0.0, 1.0);
            canvas.ring(
                wall.position,
                31.0,
                2.0 + strength * 3.0,
                [80, 255, 55, (90.0 + strength * 130.0) as u8],
            );
            binary_corruption(&mut canvas, wall.position, strength);
        }
        binary_corruption(
            &mut canvas,
            wall.position,
            1.0 - (wall.integrity / 500.0).clamp(0.0, 1.0),
        );
    }

    for shot in &game.shots {
        let alpha = ((1.0 - shot.age / 0.16) * 255.0).clamp(0.0, 255.0) as u8;
        canvas.line(shot.from, shot.to, 3.0, [90, 255, 225, alpha]);
        canvas.circle(shot.to, 7.0, [220, 255, 245, alpha]);
    }

    for shot in &game.infection_shots {
        let direction = shot.position.normalized_to(shot.target);
        let tail = Vec2::new(
            shot.position.x - direction.x * 14.0,
            shot.position.y - direction.y * 14.0,
        );
        canvas.line(tail, shot.position, 3.0, [80, 225, 35, 210]);
        canvas.circle(shot.position, 6.0, [65, 185, 25, 255]);
        canvas.ring(shot.position, 8.0, 2.0, [170, 255, 85, 245]);
    }

    for rift in &game.rifts {
        let pulse = (rift.age * 9.0).sin().abs();
        let radius = 25.0 + pulse * 12.0;
        let damage = 1.0 - (rift.health / RIFT_MAX_HEALTH).clamp(0.0, 1.0);
        let glow = (225.0 - damage * 80.0) as u8;
        canvas.ring(rift.position, radius + 8.0, 4.0, [88, 0, 160, 115]);
        canvas.ring(rift.position, radius, 7.0, [215, 25, 255, glow]);
        canvas.line(
            Vec2::new(
                rift.position.x - radius * 0.8,
                rift.position.y + radius * 0.65,
            ),
            Vec2::new(rift.position.x + radius, rift.position.y - radius * 0.55),
            3.0,
            [255, 120, 255, 245],
        );
        if damage > 0.2 {
            canvas.line(
                Vec2::new(
                    rift.position.x - radius * 0.7,
                    rift.position.y - radius * 0.7,
                ),
                Vec2::new(
                    rift.position.x + radius * 0.15,
                    rift.position.y + radius * 0.1,
                ),
                3.0,
                [15, 5, 25, 245],
            );
        }
        if damage > 0.55 {
            canvas.line(
                Vec2::new(
                    rift.position.x + radius * 0.15,
                    rift.position.y + radius * 0.1,
                ),
                Vec2::new(
                    rift.position.x + radius * 0.72,
                    rift.position.y + radius * 0.75,
                ),
                4.0,
                [15, 5, 25, 250],
            );
        }
    }

    for virus in &game.viruses {
        let wobble = virus.wobble.sin() * 3.0;
        let center = Vec2::new(virus.position.x, virus.position.y + wobble);
        let (body, edge, eyes, arms) = match virus.kind {
            VirusKind::Grunt => (
                [82, 0, 115, 245],
                [230, 35, 255, 255],
                [120, 255, 225, 255],
                6,
            ),
            VirusKind::Runner => (
                [145, 18, 35, 245],
                [255, 145, 35, 255],
                [255, 240, 90, 255],
                4,
            ),
            VirusKind::Tank => (
                [18, 38, 92, 250],
                [70, 175, 255, 255],
                [190, 245, 255, 255],
                8,
            ),
            VirusKind::Spitter => (
                [20, 92, 38, 248],
                [115, 255, 65, 255],
                [230, 255, 90, 255],
                5,
            ),
            VirusKind::Flashbang => (
                [235, 235, 215, 252],
                [255, 205, 35, 255],
                [255, 80, 25, 255],
                7,
            ),
            VirusKind::Boss => (
                [95, 0, 28, 252],
                [255, 35, 75, 255],
                [255, 215, 45, 255],
                10,
            ),
        };
        let radius = virus.radius();
        canvas.circle(center, radius, body);
        canvas.ring(
            center,
            radius,
            if virus.kind == VirusKind::Boss {
                5.0
            } else {
                3.0
            },
            edge,
        );
        if virus.kind == VirusKind::Flashbang {
            let warning_radius = radius + 7.0 + (virus.wobble * 2.5).sin().abs() * 5.0;
            canvas.ring(center, warning_radius, 3.0, [255, 245, 150, 235]);
            canvas.line(
                Vec2::new(center.x - 7.0, center.y - 7.0),
                Vec2::new(center.x + 7.0, center.y + 7.0),
                2.0,
                [255, 75, 20, 255],
            );
            canvas.line(
                Vec2::new(center.x + 7.0, center.y - 7.0),
                Vec2::new(center.x - 7.0, center.y + 7.0),
                2.0,
                [255, 75, 20, 255],
            );
        }
        for arm in 0..arms {
            let angle = arm as f32 * std::f32::consts::TAU / arms as f32 + virus.wobble * 0.12;
            let from = Vec2::new(
                center.x + angle.cos() * radius * 0.8,
                center.y + angle.sin() * radius * 0.8,
            );
            let to = Vec2::new(
                center.x + angle.cos() * (radius + 9.0),
                center.y + angle.sin() * (radius + 9.0),
            );
            canvas.line(from, to, 2.0, [140, 20, 210, 245]);
        }
        canvas.circle(
            Vec2::new(center.x - radius * 0.32, center.y - radius * 0.18),
            3.0,
            eyes,
        );
        canvas.circle(
            Vec2::new(center.x + radius * 0.32, center.y - radius * 0.18),
            3.0,
            eyes,
        );
        if virus.health < virus.max_health || virus.kind == VirusKind::Boss {
            let bar_width = if virus.kind == VirusKind::Boss {
                84
            } else {
                40
            };
            canvas.rect(
                center.x as i32 - bar_width / 2,
                center.y as i32 - radius as i32 - 15,
                bar_width,
                if virus.kind == VirusKind::Boss { 7 } else { 4 },
                [25, 8, 35, 220],
            );
            canvas.rect(
                center.x as i32 - bar_width / 2,
                center.y as i32 - radius as i32 - 15,
                (bar_width as f32 * virus.health.max(0.0) / virus.max_health) as i32,
                if virus.kind == VirusKind::Boss { 7 } else { 4 },
                [255, 55, 145, 255],
            );
            if virus.kind == VirusKind::Boss {
                canvas.text(
                    "BOSS",
                    center.x as i32 - 18,
                    center.y as i32 - radius as i32 - 27,
                    1,
                    [255, 110, 120, 255],
                );
            }
        }
    }

    if game.mouse_flash > 0.0 {
        let alpha = (game.mouse_flash / 0.12 * 220.0).clamp(0.0, 220.0) as u8;
        canvas.ring(game.mouse, 54.0, 3.0, [80, 255, 225, alpha]);
        canvas.ring(game.mouse, 15.0, 2.0, [255, 255, 255, 220]);
        canvas.line(
            Vec2::new(game.mouse.x - 25.0, game.mouse.y),
            Vec2::new(game.mouse.x + 25.0, game.mouse.y),
            1.0,
            [140, 255, 240, 210],
        );
        canvas.line(
            Vec2::new(game.mouse.x, game.mouse.y - 25.0),
            Vec2::new(game.mouse.x, game.mouse.y + 25.0),
            1.0,
            [140, 255, 240, 210],
        );
    }
    if game.heal_flash > 0.0 {
        let alpha = (game.heal_flash / 0.18 * 230.0).clamp(0.0, 230.0) as u8;
        canvas.ring(game.mouse, 46.0, 5.0, [90, 255, 70, alpha]);
        canvas.line(
            Vec2::new(game.mouse.x - 14.0, game.mouse.y),
            Vec2::new(game.mouse.x + 14.0, game.mouse.y),
            3.0,
            [180, 255, 160, alpha],
        );
        canvas.line(
            Vec2::new(game.mouse.x, game.mouse.y - 14.0),
            Vec2::new(game.mouse.x, game.mouse.y + 14.0),
            3.0,
            [180, 255, 160, alpha],
        );
    }
    if game.flashbang_timer > 0.0 {
        let alpha = if game.flashbang_timer > 0.2 {
            255
        } else {
            (game.flashbang_timer / 0.2 * 255.0).clamp(0.0, 255.0) as u8
        };
        canvas.rect(0, 0, width as i32, height as i32, [255, 255, 255, alpha]);
    }
}

pub fn draw_exit_challenge(
    frame: &mut [u8],
    width: u32,
    height: u32,
    left: u32,
    right: u32,
    input: &str,
    wrong_answer: bool,
) {
    let mut canvas = Canvas::new(frame, width, height);
    canvas.rect(0, 0, width as i32, height as i32, [8, 18, 34, 190]);

    let panel_width = 520_i32.min(width as i32 - 40).max(300);
    let panel_height = 260_i32.min(height as i32 - 40).max(220);
    let x = (width as i32 - panel_width) / 2;
    let y = (height as i32 - panel_height) / 2;
    canvas.rect(x, y, panel_width, panel_height, [245, 248, 252, 255]);
    canvas.rect(x, y, panel_width, 8, [0, 103, 192, 255]);
    canvas.text("DESKTOP DEFENDER", x + 28, y + 28, 2, [12, 58, 105, 255]);
    canvas.text("POTWIERDZ WYJSCIE", x + 28, y + 62, 1, [45, 55, 68, 255]);

    let equation = format!("{left} x {right} = ?");
    canvas.text(&equation, x + 28, y + 100, 2, [8, 20, 35, 255]);
    canvas.rect(x + 28, y + 137, panel_width - 56, 42, [255, 255, 255, 255]);
    canvas.rect(x + 28, y + 177, panel_width - 56, 2, [0, 103, 192, 255]);
    let answer = if input.is_empty() {
        "_".to_owned()
    } else {
        format!("{input}_")
    };
    canvas.text(&answer, x + 40, y + 148, 2, [5, 25, 48, 255]);

    if wrong_answer {
        canvas.text(
            "BLEDNY WYNIK - SPROBUJ PONOWNIE",
            x + 28,
            y + 194,
            1,
            [190, 30, 35, 255],
        );
    } else {
        canvas.text(
            "WPISZ WYNIK I NACISNIJ ENTER",
            x + 28,
            y + 194,
            1,
            [70, 78, 88, 255],
        );
    }
    canvas.text(
        "BACKSPACE USUWA CYFRE",
        x + 28,
        y + 218,
        1,
        [95, 105, 118, 255],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translucent_effect_blends_without_punching_a_hole() {
        let mut frame = [0_u8; 4];
        let mut canvas = Canvas::new(&mut frame, 1, 1);
        canvas.pixel(0, 0, [0, 0, 200, 255]);
        canvas.pixel(0, 0, [200, 0, 0, 128]);

        assert_eq!(frame, [100, 0, 99, 255]);
    }

    #[test]
    fn tower_sprite_is_valid_and_transparent() {
        let sprite = tower_sprite();
        assert!(sprite.width >= 48 && sprite.height >= 48);
        let pixels = sprite.pixels.as_chunks::<4>().0;
        assert!(pixels.iter().any(|pixel| pixel[3] == 0));
        assert!(pixels.iter().any(|pixel| pixel[3] == 255));
    }

    #[test]
    fn wall_sprite_is_valid_and_transparent() {
        let sprite = wall_sprite();
        assert!(sprite.width >= 48 && sprite.height >= 48);
        let pixels = sprite.pixels.as_chunks::<4>().0;
        assert!(pixels.iter().any(|pixel| pixel[3] == 0));
        assert!(pixels.iter().any(|pixel| pixel[3] >= 240));
    }
}
