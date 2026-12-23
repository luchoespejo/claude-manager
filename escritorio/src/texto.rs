//! Comparar textos como los escribe una persona: sin mayúsculas ni tildes.

fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    }
}

pub fn llano(t: &str) -> String {
    t.to_lowercase().chars().map(sin_tilde).collect()
}

/// Están todas las palabras de `busca`, en cualquier orden. Los dos ya pasaron por `llano`.
pub fn coincide(en: &str, busca: &str) -> bool {
    busca.split_whitespace().all(|p| en.contains(p))
}
