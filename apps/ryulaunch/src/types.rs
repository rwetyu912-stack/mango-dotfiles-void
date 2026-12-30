#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    All,
    Favorites,
    Development,
    Graphics,
    Internet,
    Multimedia,
    Office,
    Games,
    System,
    Utilities,
    Education,
    Settings,
}

pub const GROUP_ORDER: [Category; 10] = [
    Category::Development,
    Category::Graphics,
    Category::Internet,
    Category::Multimedia,
    Category::Office,
    Category::Games,
    Category::System,
    Category::Utilities,
    Category::Education,
    Category::Settings,
];

pub fn category_label(cat: Category) -> &'static str {
    match cat {
        Category::All => "Semua",
        Category::Favorites => "Favorit",
        Category::Development => "Dev",
        Category::Graphics => "Grafis",
        Category::Internet => "Internet",
        Category::Multimedia => "Media",
        Category::Office => "Kantor",
        Category::Games => "Game",
        Category::System => "Sistem",
        Category::Utilities => "Utilitas",
        Category::Education => "Edukasi",
        Category::Settings => "Atur",
    }
}

pub fn category_search_words(cat: Category) -> &'static str {
    match cat {
        Category::All => "all semua",
        Category::Favorites => "favorite favourite favorit starred pinned",
        Category::Development => "development dev programming pemrograman",
        Category::Graphics => "graphics grafis design desain",
        Category::Internet => "internet network jaringan",
        Category::Multimedia => "multimedia media audio video",
        Category::Office => "office kantor",
        Category::Games => "game games permainan",
        Category::System => "system sistem",
        Category::Utilities => "utility utilities utilitas",
        Category::Education => "education edukasi",
        Category::Settings => "settings pengaturan atur",
    }
}

pub fn category_glyph(cat: Category) -> &'static str {
    match cat {
        Category::All => "\u{f00a}",
        Category::Favorites => "\u{f005}",
        Category::Development => "\u{f121}",
        Category::Graphics => "\u{f03e}",
        Category::Internet => "\u{f0ac}",
        Category::Multimedia => "\u{f008}",
        Category::Office => "\u{f0f6}",
        Category::Games => "\u{f11b}",
        Category::System => "\u{f013}",
        Category::Utilities => "\u{f0ad}",
        Category::Education => "\u{f02d}",
        Category::Settings => "\u{f1de}",
    }
}

pub fn category_from_slug(slug: &str) -> Option<Category> {
    let lower = slug.to_ascii_lowercase();
    let by_name = match lower.as_str() {
        "all" => Some(Category::All),
        "favorites" => Some(Category::Favorites),
        "development" => Some(Category::Development),
        "graphics" => Some(Category::Graphics),
        "internet" => Some(Category::Internet),
        "multimedia" => Some(Category::Multimedia),
        "office" => Some(Category::Office),
        "games" => Some(Category::Games),
        "system" => Some(Category::System),
        "utilities" => Some(Category::Utilities),
        "education" => Some(Category::Education),
        "settings" => Some(Category::Settings),
        _ => None,
    };
    if by_name.is_some() {
        return by_name;
    }
    match lower.as_str() {
        "semua" => Some(Category::All),
        "favorit" | "fav" => Some(Category::Favorites),
        "dev" => Some(Category::Development),
        "grafis" => Some(Category::Graphics),
        "media" => Some(Category::Multimedia),
        "kantor" => Some(Category::Office),
        "sistem" => Some(Category::System),
        "utilitas" => Some(Category::Utilities),
        "edukasi" => Some(Category::Education),
        "atur" => Some(Category::Settings),
        _ => None,
    }
}

pub fn group_from_desktop_categories(raw: &str) -> Category {
    let mut has_dev = false;
    let mut has_graphics = false;
    let mut has_internet = false;
    let mut has_multimedia = false;
    let mut has_office = false;
    let mut has_games = false;
    let mut has_system = false;
    let mut has_utilities = false;
    let mut has_education = false;
    let mut has_settings = false;

    for tok_raw in raw.split(';') {
        let tok = tok_raw.trim_matches(|c| c == ' ' || c == '\t');
        match tok {
            "Development" => has_dev = true,
            "Graphics" => has_graphics = true,
            "Network" => has_internet = true,
            "AudioVideo" | "Audio" | "Video" | "Player" | "Recorder" => has_multimedia = true,
            "Office" => has_office = true,
            "Game" => has_games = true,
            "System" => has_system = true,
            "Utility" => has_utilities = true,
            "Education" | "Science" => has_education = true,
            "Settings" => has_settings = true,
            _ => {}
        }
    }

    if has_games {
        Category::Games
    } else if has_dev {
        Category::Development
    } else if has_graphics {
        Category::Graphics
    } else if has_internet {
        Category::Internet
    } else if has_multimedia {
        Category::Multimedia
    } else if has_office {
        Category::Office
    } else if has_education {
        Category::Education
    } else if has_settings {
        Category::Settings
    } else if has_system {
        Category::System
    } else if has_utilities {
        Category::Utilities
    } else {
        Category::Utilities
    }
}

#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub id_fold: String,
    pub name: String,
    pub name_fold: String,
    pub generic: String,
    pub generic_fold: String,
    pub comment: String,
    pub comment_fold: String,
    pub keywords_fold: String,
    pub icon: String,
    pub icon_path: Option<String>,
    pub icon_checked: bool,
    pub exec: String,
    pub workdir: String,
    pub terminal: bool,
    pub group: Category,
    pub group_label: String,
    pub favorite: bool,
    pub use_count: u32,
    pub last_used: i64,
}

impl App {
    #[allow(dead_code)]
    pub fn blank(
        id: &str,
        name: &str,
        generic: &str,
        comment: &str,
        keywords: &str,
        group: Category,
    ) -> App {
        App {
            id: id.to_string(),
            id_fold: id.to_ascii_lowercase(),
            name: name.to_string(),
            name_fold: name.to_ascii_lowercase(),
            generic: generic.to_string(),
            generic_fold: generic.to_ascii_lowercase(),
            comment: comment.to_string(),
            comment_fold: comment.to_ascii_lowercase(),
            keywords_fold: keywords.to_ascii_lowercase(),
            icon: String::new(),
            icon_path: None,
            icon_checked: false,
            exec: String::new(),
            workdir: String::new(),
            terminal: false,
            group,
            group_label: String::new(),
            favorite: false,
            use_count: 0,
            last_used: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ResultItem {
    pub app_index: usize,
    pub score: f32,
    pub mask: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_map_to_one_primary_category() {
        assert_eq!(
            group_from_desktop_categories("System;TerminalEmulator;"),
            Category::System
        );
        assert_eq!(
            group_from_desktop_categories("Network;WebBrowser;"),
            Category::Internet
        );
        assert_eq!(
            group_from_desktop_categories("Graphics;Development;"),
            Category::Development
        );
        assert_eq!(
            group_from_desktop_categories("AudioVideo;"),
            Category::Multimedia
        );
        assert_eq!(
            group_from_desktop_categories("Game;ActionGame;"),
            Category::Games
        );
        assert_eq!(group_from_desktop_categories(""), Category::Utilities);
    }
}
