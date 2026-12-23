//! Forms used twice: for the global profile (edit values directly) and for
//! app/site profiles (each option can inherit or override).

use caxi_core::scroll::SPEED_NAMES;
use caxi_core::{Appearance, Overrides, ScrollDelivery, Settings};
use eframe::egui::{self, RichText, Ui};

use super::preview;
use super::widgets::*;
use crate::text;

pub enum Form<'a> {
    Direct(&'a mut Settings),
    Ov {
        o: &'a mut Overrides,
        base: &'a Settings,
    },
}

impl Form<'_> {
    /// Settings that apply with the current edits.
    pub fn effective(&self) -> Settings {
        match self {
            Form::Direct(s) => (**s).clone(),
            Form::Ov { o, base } => {
                let mut s = (*base).clone();
                o.apply_to(&mut s);
                s
            }
        }
    }

    fn is_override(&self) -> bool {
        matches!(self, Form::Ov { .. })
    }
}

/// `t!(form, appearance.bg_color)` -> the matching [`Target`] for that field.
macro_rules! t {
    ($form:expr, $($p:ident).+) => {
        match &mut *$form {
            Form::Direct(s) => Target::Direct(&mut s.$($p).+),
            Form::Ov { o, base } => Target::Override {
                value: &mut o.$($p).+,
                inherited: &base.$($p).+,
            },
        }
    };
}

pub fn appearance_form(ui: &mut Ui, form: &mut Form, preview_request: &mut Option<Appearance>) {
    let eff = form.effective().appearance;
    preview::show(ui, &eff);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .button("Testar na tela")
            .on_hover_text(
                "Mostra etiquetas de exemplo sobre a sua área de trabalho por alguns segundos.",
            )
            .clicked()
        {
            *preview_request = Some(eff.clone());
        }
        let reset = if form.is_override() {
            "Herdar tudo do global"
        } else {
            "Restaurar aparência padrão"
        };
        if ui.button(reset).clicked() {
            match form {
                Form::Direct(s) => s.appearance = Appearance::default(),
                Form::Ov { o, .. } => o.appearance = Default::default(),
            }
        }
    });

    section(ui, "Cores");
    row(
        ui,
        "Cor de fundo",
        t!(form, appearance.bg_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        "Opacidade do fundo",
        t!(form, appearance.bg_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );
    row(
        ui,
        "Cor das letras",
        t!(form, appearance.text_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        "Opacidade das letras",
        t!(form, appearance.text_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );
    hint(ui, "O fundo pode ficar quase transparente (0%) e as letras continuam visíveis; as duas opacidades são independentes.");

    section(ui, "Borda");
    row(
        ui,
        "Mostrar borda",
        t!(form, appearance.border_enabled),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Ativada"),
    );
    row(
        ui,
        "Cor da borda",
        t!(form, appearance.border_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        "Opacidade da borda",
        t!(form, appearance.border_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );

    section(ui, "Tamanho e forma");
    row(
        ui,
        "Tamanho da fonte",
        t!(form, appearance.font_size),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 8..=48).suffix(" px"));
        },
    );
    row(
        ui,
        "Espessura da fonte",
        t!(form, appearance.font_weight),
        |v| weight_name(*v),
        |ui, v| {
            let mut w = *v as u32;
            ui.add(egui::Slider::new(&mut w, 100..=900).step_by(100.0));
            *v = w as u16;
            ui.label(weight_name(*v));
        },
    );
    row(
        ui,
        "Tamanho da etiqueta (margem interna)",
        t!(form, appearance.label_padding),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0..=20).suffix(" px"));
        },
    );
    row(
        ui,
        "Arredondamento dos cantos",
        t!(form, appearance.corner_radius),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0..=24).suffix(" px"));
        },
    );
}

pub fn alphabet_form(ui: &mut Ui, form: &mut Form) {
    row(
        ui,
        "Letras das etiquetas",
        t!(form, alphabet),
        |v| v.clone(),
        |ui, v| {
            ui.add(
                egui::TextEdit::singleline(v)
                    .desired_width(190.0)
                    .font(egui::TextStyle::Monospace),
            );
        },
    );
    let eff = form.effective().alphabet;
    match caxi_core::validate_alphabet(&eff) {
        Ok(clean) => {
            let sample = caxi_core::generate_labels(&clean, 12)
                .join("  ")
                .to_uppercase();
            hint(ui, &format!("Primeiras etiquetas: {sample}"));
        }
        Err(e) => {
            ui.label(
                RichText::new(text::alphabet_error(&e))
                    .small()
                    .color(err(ui)),
            );
        }
    }
    hint(
        ui,
        "Dica: letras da linha central do teclado (ASDFGHJKL) são as mais rápidas de alcançar.",
    );
}

pub fn shortcuts_form(ui: &mut Ui, sx: &mut Sx, form: &mut Form, show_global_keys: bool) {
    section(ui, "Atalhos globais");
    if show_global_keys {
        row(
            ui,
            "Mostrar etiquetas",
            t!(form, hint_hotkey),
            |v| v.to_string(),
            |ui, v| hotkey_field(ui, sx, "hint", v),
        );
        row(
            ui,
            "Etiquetas da barra de tarefas",
            t!(form, taskbar_hotkey),
            |v| v.to_string(),
            |ui, v| hotkey_field(ui, sx, "taskbar", v),
        );
        row(
            ui,
            "Ativar/desativar rolagem",
            t!(form, scroll_toggle_hotkey),
            |v| v.to_string(),
            |ui, v| hotkey_field(ui, sx, "scroll", v),
        );
    } else {
        hint(ui, "Perfis de site herdam os atalhos globais do navegador: o Windows registra um atalho global por vez, sem saber em qual site você está. Use um perfil do aplicativo para mudá-los.");
    }
    if show_global_keys {
        let e = form.effective();
        if [e.hint_hotkey, e.taskbar_hotkey, e.scroll_toggle_hotkey]
            .iter()
            .any(|h| h.may_conflict_with_altgr())
        {
            ui.label(RichText::new(text::ALTGR_WARNING).small().color(warn(ui)));
        }
    }
    section(ui, "Teclas do modo de rolagem");
    row(
        ui,
        "Teclas de rolagem",
        t!(form, scroll.keys),
        |k| format!("{} {} {} {}", k.down, k.up, k.left, k.right),
        |ui, k| {
            egui::Grid::new(ui.scope_id().with("scroll-keys"))
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("Para baixo");
                    key_field(ui, sx, "k-down", &mut k.down);
                    ui.end_row();
                    ui.label("Para cima");
                    key_field(ui, sx, "k-up", &mut k.up);
                    ui.end_row();
                    ui.label("Para a esquerda");
                    key_field(ui, sx, "k-left", &mut k.left);
                    ui.end_row();
                    ui.label("Para a direita");
                    key_field(ui, sx, "k-right", &mut k.right);
                    ui.end_row();
                    for (i, name) in SPEED_NAMES.iter().enumerate() {
                        ui.label(format!("Velocidade {name}"));
                        key_field(ui, sx, &format!("k-speed{i}"), &mut k.speeds[i]);
                        ui.end_row();
                    }
                    ui.label("Próxima área de rolagem");
                    key_field(ui, sx, "k-area", &mut k.next_area);
                    ui.end_row();
                    ui.label("Sair do modo de rolagem");
                    key_field(ui, sx, "k-exit", &mut k.exit);
                    ui.end_row();
                });
        },
    );
    hint(ui, "As teclas de rolagem só valem enquanto o modo está ativo e são ignoradas com Ctrl, Alt, Shift ou Win pressionados.");
}

pub fn scroll_form(ui: &mut Ui, form: &mut Form) {
    section(ui, "Velocidades");
    row(
        ui,
        "Multiplicadores (lenta … muito rápida)",
        t!(form, scroll.speeds),
        |s| format!("{}× {}× {}× {}×", s[0], s[1], s[2], s[3]),
        |ui, s| {
            for (i, v) in s.iter_mut().enumerate() {
                ui.add(
                    egui::DragValue::new(v)
                        .speed(0.05)
                        .range(0.1..=20.0)
                        .suffix("×"),
                )
                .on_hover_text(SPEED_NAMES[i]);
            }
        },
    );
    row(
        ui,
        "Velocidade ao iniciar",
        t!(form, scroll.default_speed),
        |v| SPEED_NAMES[(*v as usize).min(3)].to_string(),
        |ui, v| {
            egui::ComboBox::from_id_salt(ui.scope_id().with("default-speed"))
                .selected_text(SPEED_NAMES[(*v as usize).min(3)])
                .show_ui(ui, |ui| {
                    for (i, n) in SPEED_NAMES.iter().enumerate() {
                        ui.selectable_value(v, i as u8, *n);
                    }
                });
        },
    );
    row(
        ui,
        "Sensibilidade",
        t!(form, scroll.sensitivity),
        |v| format!("{v:.1} cliques/s"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 1.0..=40.0).suffix(" cliques da roda/s"));
        },
    );
    row(
        ui,
        "Velocidade máxima",
        t!(form, scroll.max_speed),
        |v| format!("{v:.1}×"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0.5..=30.0).suffix("×"));
        },
    );

    section(ui, "Comportamento");
    row(
        ui,
        "Rolagem suave",
        t!(form, scroll.smooth),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Ativada"),
    );
    row(
        ui,
        "Aceleração progressiva",
        t!(form, scroll.acceleration),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Ativada"),
    );
    row(
        ui,
        "Tempo até a velocidade máxima",
        t!(form, scroll.accel_time_ms),
        |v| format!("{v} ms"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 100..=5000).suffix(" ms"));
        },
    );
    row(
        ui,
        "Rolagem vertical",
        t!(form, scroll.vertical),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Ativada"),
    );
    row(
        ui,
        "Rolagem horizontal",
        t!(form, scroll.horizontal),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Ativada"),
    );
    // The effective values decide what is enabled (a profile inherits the rest).
    let eff_scroll = form.effective().scroll;
    let show_ind = eff_scroll.show_indicator;
    let auto_hide = eff_scroll.auto_hide_indicator;
    row(
        ui,
        "Indicador de velocidade",
        t!(form, scroll.show_indicator),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Mostrar"),
    );
    row(
        ui,
        "Ocultação automática",
        t!(form, scroll.auto_hide_indicator),
        |v| yes_no(*v),
        |ui, v| {
            ui.add_enabled_ui(show_ind, |ui| {
                ui.vertical(|ui| {
                    ui.checkbox(v, "Ocultar automaticamente o indicador de rolagem");
                    ui.label(
                        egui::RichText::new(
                            "Oculta o indicador após alguns segundos, mantendo o modo de rolagem ativo.",
                        )
                        .small()
                        .weak(),
                    );
                });
            });
        },
    );
    row(
        ui,
        "Tempo de exibição",
        t!(form, scroll.indicator_duration_ms),
        |v| format!("{} s", *v / 1000),
        |ui, v| {
            ui.add_enabled_ui(show_ind && auto_hide, |ui| {
                let mut secs = (*v / 1000).clamp(
                    caxi_core::scroll::MIN_INDICATOR_DURATION_MS / 1000,
                    caxi_core::scroll::MAX_INDICATOR_DURATION_MS / 1000,
                );
                let r = ui.add(
                    egui::DragValue::new(&mut secs)
                        .range(
                            caxi_core::scroll::MIN_INDICATOR_DURATION_MS / 1000
                                ..=caxi_core::scroll::MAX_INDICATOR_DURATION_MS / 1000,
                        )
                        .suffix(" segundos"),
                );
                if r.changed() {
                    *v = secs * 1000;
                }
            });
        },
    );
    row(
        ui,
        "Sair ao trocar de janela",
        t!(form, scroll.exit_on_focus_change),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Sim"),
    );
    row(
        ui,
        "Pausar ao digitar em campos de texto",
        t!(form, scroll.pass_through_in_text_fields),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, "Sim"),
    );
    hint(ui, "Segurar a tecla rola continuamente; soltar interrompe na hora. Dá para trocar a velocidade (1–4) sem sair do modo. Com a pausa ativada, se o Caxi não conseguir identificar o campo em foco, as teclas passam para o aplicativo.");

    section(ui, "Como a rolagem é enviada");
    row(
        ui,
        "Método",
        t!(form, scroll.delivery),
        |d| delivery_name(*d).to_string(),
        |ui, v| {
            egui::ComboBox::from_id_salt(ui.scope_id().with("delivery"))
                .selected_text(delivery_name(*v))
                .show_ui(ui, |ui| {
                    for d in [
                        ScrollDelivery::WheelMessage,
                        ScrollDelivery::WheelInput,
                        ScrollDelivery::UiaPattern,
                    ] {
                        ui.selectable_value(v, d, delivery_name(d));
                    }
                });
        },
    );
    hint(ui, "Roda por mensagem (padrão) não move o mouse. Se algum programa não rolar, tente “Roda real” (move o ponteiro) ou “Acessibilidade” (passos maiores).");
}

fn yes_no(b: bool) -> String {
    if b { "sim" } else { "não" }.into()
}

pub fn weight_name(w: u16) -> String {
    match w {
        0..=199 => "Fina",
        200..=399 => "Leve",
        400..=499 => "Normal",
        500..=599 => "Média",
        600..=699 => "Seminegrito",
        700..=799 => "Negrito",
        _ => "Extranegrito",
    }
    .into()
}

fn delivery_name(d: ScrollDelivery) -> &'static str {
    match d {
        ScrollDelivery::WheelMessage => "Roda por mensagem (sem mover o mouse)",
        ScrollDelivery::WheelInput => "Roda real (move o ponteiro)",
        ScrollDelivery::UiaPattern => "Acessibilidade (ScrollPattern)",
    }
}
