//! Fechas como las mandan GitHub y Jira, sin traer un calendario entero para eso.

pub fn ahora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn hace(at: i64) -> String {
    match (ahora() - at).max(0) / 60 {
        0 => tr!("recién").into(),
        m @ 1..60 => trf!("hace {m} min", "{m} min ago"),
        m @ 60..1440 => trf!("hace {} h", "{} h ago", m / 60),
        m => trf!("hace {} d", "{} d ago", m / 1440),
    }
}

/// «5 dic», de los días desde 1970.
pub fn dia_mes(n: i64) -> String {
    const MESES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let z = n + 719_468;
    let del_siglo = z.rem_euclid(146_097);
    let ano = (del_siglo - del_siglo / 1460 + del_siglo / 36_524 - del_siglo / 146_096) / 365;
    let del_ano = del_siglo - (365 * ano + ano / 4 - ano / 100);
    let m = (5 * del_ano + 2) / 153;
    let (dia, mes) = (del_ano - (153 * m + 2) / 5 + 1, ((m + 2) % 12) as usize);
    trf!(
        "{dia} {}",
        "{} {dia}",
        if crate::idioma::ingles() { MONTHS[mes] } else { MESES[mes] }
    )
}

/// Días desde 1970 de una fecha del calendario (el algoritmo de Howard Hinnant).
pub fn dias(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let del_siglo = a - era * 400;
    let del_ano = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + del_siglo * 365 + del_siglo / 4 - del_siglo / 100 + del_ano - 719_468
}

/// Hace cuánto fue una fecha escrita, o nada si no se entiende.
pub fn hace_iso(t: &str) -> String {
    iso(t).map(hace).unwrap_or_default()
}

/// Los segundos Unix de «2026-12-20T10:11:12.000-0300», «…Z» o «2026-12-20» sola.
pub fn iso(t: &str) -> Option<i64> {
    let n = |desde: usize, hasta: usize| t.get(desde..hasta)?.parse::<i64>().ok();
    let dia = dias(n(0, 4)?, n(5, 7)?, n(8, 10)?) * 86_400;
    if t.len() == 10 {
        return Some(dia);
    }
    let hora = n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let resto = t.get(19..)?;
    let corrido = match resto.find(['+', '-']) {
        None => 0,
        Some(i) => {
            let z: String = resto[i + 1..].chars().filter(char::is_ascii_digit).collect();
            let s = z.get(..2)?.parse::<i64>().ok()? * 3600 + z.get(2..4).map_or(Some(0), |m| m.parse().ok())? * 60;
            if resto[i..].starts_with('-') { -s } else { s }
        }
    };
    Some(dia + hora - corrido)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_dia_y_el_mes_salen_de_la_misma_cuenta() {
        for (a, m, d, texto) in [
            (2026, 12, 23, "23 dic"),
            (2028, 2, 29, "29 feb"),
            (2027, 1, 1, "1 ene"),
            (2027, 3, 1, "1 mar"),
        ] {
            assert_eq!(dia_mes(dias(a, m, d)), texto);
        }
    }

    #[test]
    fn lee_las_fechas_de_github_y_de_jira() {
        assert_eq!(iso("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(iso("2026-12-22T12:00:00Z"), iso("2026-12-22T09:00:00.000-0300"));
        assert_eq!(iso("2026-12-22T12:00:00+05:30"), iso("2026-12-22T06:30:00Z"));
        assert_eq!(iso("2024-03-01").unwrap() - iso("2024-02-28").unwrap(), 2 * 86_400);
        assert_eq!(iso("cualquier cosa"), None);
        assert_eq!(iso(""), None);
    }
}
