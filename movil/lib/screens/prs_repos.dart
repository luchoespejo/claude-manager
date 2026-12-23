import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../prs.dart';
import '../textos.dart';
import '../theme.dart';

/// Elegir qué repos se ven en la pestaña PRs de este celular. La lista sale de la última bandeja guardada (los repos que
/// tienen PRs abiertos) más los que ya están ocultos, así un repo oculto sin PRs hoy se puede volver a mostrar. Cada tilde
/// se guarda al tocarla: no hay botón de guardar que olvidarse.
class ElegirReposPr extends StatefulWidget {
  const ElegirReposPr({super.key});

  @override
  State<ElegirReposPr> createState() => _ElegirReposPrState();
}

class _ElegirReposPrState extends State<ElegirReposPr> {
  /// Repo → cuántos PRs abiertos tenía en la última bandeja.
  Map<String, int> _repos = {};
  Set<String> _ocultos = {};
  bool _listo = false;

  @override
  void initState() {
    super.initState();
    _leer();
  }

  Future<void> _leer() async {
    await ReposPr.leer();
    final cuenta = <String, int>{};
    try {
      final p = await SharedPreferences.getInstance();
      final t = p.getString('prs_bandeja');
      if (t != null) {
        final b = BandejaPr.desde(jsonDecode(t) as Map<String, dynamic>);
        for (final pr in b.prs) {
          cuenta[pr.repo] = (cuenta[pr.repo] ?? 0) + 1;
        }
      }
    } catch (_) {
      // sin bandeja guardada solo se ven los ocultos
    }
    final ocultos = ReposPr.ocultos.value;
    for (final r in ocultos) {
      cuenta.putIfAbsent(r, () => 0);
    }
    if (!mounted) return;
    setState(() {
      _repos = cuenta;
      _ocultos = {...ocultos};
      _listo = true;
    });
  }

  void _poner(Set<String> ocultos) {
    setState(() => _ocultos = ocultos);
    ReposPr.guardar(ocultos);
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    // Por dueño y, dentro, por nombre: es como se buscan los repos de memoria.
    final porDueno = <String, List<String>>{};
    for (final r in _repos.keys.toList()..sort()) {
      porDueno.putIfAbsent(r.split('/').first, () => []).add(r);
    }
    return Scaffold(
      appBar: AppBar(title: const Text(T.prsReposTitulo)),
      body: !_listo
          ? const SizedBox.shrink()
          : ListView(
              padding: const EdgeInsets.only(bottom: 24),
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
                  child: Text(T.prsReposAyuda, style: tt.bodySmall),
                ),
                if (_repos.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(24),
                    child: Text(
                      T.prsReposVacio,
                      textAlign: TextAlign.center,
                      style: tt.bodyMedium,
                    ),
                  )
                else
                  Row(
                    children: [
                      TextButton(
                        key: const Key('prs-repos-todos'),
                        onPressed: () => _poner({}),
                        child: const Text(T.prsReposTodos),
                      ),
                      TextButton(
                        key: const Key('prs-repos-ninguno'),
                        onPressed: () => _poner({..._repos.keys}),
                        child: const Text(T.prsReposNinguno),
                      ),
                    ],
                  ),
                for (final e in porDueno.entries) ...[
                  Padding(
                    padding: const EdgeInsets.fromLTRB(16, 12, 16, 2),
                    child: Text(
                      e.key.toUpperCase(),
                      style: TextStyle(
                        color: C.mute,
                        fontSize: 11,
                        letterSpacing: 0.6,
                      ),
                    ),
                  ),
                  for (final r in e.value)
                    CheckboxListTile(
                      key: Key('prs-repos-$r'),
                      dense: true,
                      value: !_ocultos.contains(r),
                      title: Text(r.split('/').last),
                      secondary: Text('${_repos[r]}', style: tt.bodySmall),
                      controlAffinity: ListTileControlAffinity.leading,
                      onChanged: (v) => _poner(
                        v == true
                            ? ({..._ocultos}..remove(r))
                            : ({..._ocultos, r}),
                      ),
                    ),
                ],
              ],
            ),
    );
  }
}
