//! Only the data missing from the protocol descriptor needs to travel with
//! the engine. Embed project-authored skills once, including in ejected builds.
use bern_ir::Application;
use std::{fs, io, path::Path};

fn developer_skills(project: &Path) -> io::Result<Vec<(String, String)>> {
    let root = project.join("skills");
    match root.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
        Ok(m) if !m.is_dir() => return Ok(Vec::new()),
        _ => {}
    }
    let mut skills = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("SKILL.md");
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() => continue,
            _ => {}
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("Skill folder names must be UTF-8"))?;
        if name.len() > 128 || name.trim().is_empty() || name.chars().any(char::is_control) {
            return Err(io::Error::other(
                "Expected a skill folder name of 1–128 UTF-8 bytes without control characters",
            ));
        }
        let text = fs::read_to_string(path)
            .map_err(|e| io::Error::new(e.kind(), format!("skills/{name}/SKILL.md: {e}")))?;
        if text.trim().is_empty() {
            return Err(io::Error::other(format!("skills/{name}/SKILL.md is empty")));
        }
        skills.push((name, text));
    }
    skills.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(skills)
}

pub(crate) fn expression(app: &Application, project: &Path) -> String {
    let developer = match developer_skills(project) {
        Ok(skills) => skills,
        Err(e) => {
            return format!(
                "compile_error!({:?})",
                format!("Cannot bundle application skills: {e}")
            );
        }
    };
    let name = app
        .app
        .name
        .get(&app.languages.default)
        .unwrap_or(&app.app.id);
    let windows = app
        .windows
        .windows
        .iter()
        .map(|w| {
            (
                w.id.as_str(),
                w.title.get(&app.languages.default).unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    let players = app
        .players
        .iter()
        .map(|p| (&p.id, &p.doc))
        .collect::<Vec<_>>();
    format!(
        "::bern::agent::ApplicationSkills {{ name: {name:?}, version: {:?}, windows: &{windows:?}, primary: {:?}, players: &{players:?}, languages: &{:?}, developer: &{developer:?} }}",
        app.app.version, app.windows.primary, app.languages.supported
    )
}

#[test]
fn bundles_only_direct_regular_utf8_guides_in_stable_order() -> io::Result<()> {
    let project = std::env::temp_dir().join(format!("bern-agent-guides-{}", std::process::id()));
    fs::create_dir(&project)?;
    assert!(developer_skills(&project)?.is_empty());
    let root = project.join("skills");
    for id in ["z", "a", "a/nested"] {
        fs::create_dir_all(root.join(id))?;
        fs::write(root.join(id).join("SKILL.md"), format!("# 指南 {id}"))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(root.join("a"), root.join("alias"))?;
        fs::create_dir(root.join("linked"))?;
        symlink(root.join("z/SKILL.md"), root.join("linked/SKILL.md"))?;
    }
    assert_eq!(
        developer_skills(&project)?,
        [
            ("a".into(), "# 指南 a".into()),
            ("z".into(), "# 指南 z".into())
        ]
    );
    for malformed in [&[0xff][..], b"  \n"] {
        fs::write(root.join("z/SKILL.md"), malformed)?;
        let err = developer_skills(&project).unwrap_err();
        assert!(err.to_string().contains("skills/z/SKILL.md"));
    }
    fs::remove_dir_all(project)
}
