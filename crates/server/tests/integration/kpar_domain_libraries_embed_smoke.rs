//! Smoke tests: config-driven embedded KPAR libraries (domain and view renderings).

use crate::common::with_isolated_data_dir;
use spec42::cli::{CheckArgs, Cli, OutputFormat};
use spec42::kpar_libraries::{embedded_archive, embedded_entry};
use spec42::{perform_check, perform_doctor};
use tempfile::TempDir;

const DOMAIN_SMOKE_MODEL: &str = r#"package KparDomainLibrariesSmoke {
  private import Elan8::Units::Money::*;

  part def Robot {
    // TODO(follow-up): restore a currency literal after the domain KPAR makes MonetaryUnit a
    // subtype of MeasurementReferences::MeasurementUnit. The immutable unit catalog deliberately
    // does not infer semantic roles from the `Unit` suffix.
    attribute bomCost : MonetaryAmount;
  }
}
"#;

fn diagnostic_codes(report: &workspace::HostValidationReport) -> Vec<String> {
    report
        .documents
        .iter()
        .flat_map(|document| document.diagnostics.iter())
        .map(|diagnostic| diagnostic.code.clone())
        .collect()
}

fn empty_cli() -> Cli {
    Cli {
        config_path: None,
        library_paths: vec![],
        stdlib_path: None,
        kpar_library_paths: Vec::new(),
        project_libraries: Vec::new(),
        disabled_kpar_libraries: Vec::new(),
        no_stdlib: false,
        stdio: false,
        command: None,
    }
}

fn doctor_library<'a>(
    report: &'a spec42::DoctorReport,
    id: &str,
) -> Option<&'a spec42::environment::DoctorKparLibrary> {
    report
        .kpar_libraries
        .iter()
        .find(|library| library.id == id)
}

#[cfg(feature = "embed-kpar-libraries")]
#[test]
fn embedded_kpar_domain_libraries_resolve_elan8_money_types() {
    let archive = embedded_archive("domain").unwrap_or(&[]);
    if archive.is_empty() {
        eprintln!(
            "Skipping embedded_kpar_domain_libraries_resolve_elan8_money_types: \
             rebuild after packing domain KPAR with embed-kpar-libraries enabled"
        );
        return;
    }
    assert!(
        embedded_entry("domain").is_some(),
        "domain must be present in generated KPAR registry"
    );

    with_isolated_data_dir(|| {
        let temp = TempDir::new().expect("temp workspace");
        let model_path = temp.path().join("kpar-domain-smoke.sysml");
        std::fs::write(&model_path, DOMAIN_SMOKE_MODEL).expect("write smoke model");

        let cli = empty_cli();
        let doctor = perform_doctor(&cli).expect("doctor");
        let domain = doctor_library(&doctor, "domain").expect("domain in doctor.kpar_libraries");
        assert_eq!(
            domain.source_kind, "bundled",
            "expected bundled domain libraries, got {:?}",
            domain.source_kind
        );
        assert!(
            domain.status.is_installed,
            "expected installed domain libraries status: {:?}",
            domain.status
        );

        let args = CheckArgs {
            path: model_path,
            workspace_root: None,
            format: OutputFormat::Json,
            warnings_as_errors: false,
            baseline: None,
            strict_diagnostics: false,
        };

        let report = perform_check(&cli, &args).expect("check");
        let codes = diagnostic_codes(&report);
        for code in ["unresolved_import_target", "unresolved_type_reference"] {
            assert!(
                !codes.iter().any(|actual| actual == code),
                "Elan8::Units::Money types should resolve via embedded domain KPAR: {codes:?}"
            );
        }
        assert_eq!(
            report.summary.error_count, 0,
            "expected no errors in domain libraries smoke model: {:?}",
            report.documents
        );
    });
}

/// A satisfaction matrix as Create View writes it: no import, no library path.
const RENDERINGS_SMOKE_MODEL: &str = r#"package RenderingsSmoke {
    package Requirements {
        requirement fast;
    }
    part car;
    satisfy Requirements::fast by car;
    view requirementsMatrix : StandardViewDefinitions::GridView {
        expose Requirements::**;
        expose car;
        render Spec42ViewRenderings::asSatisfactionMatrix;
    }
}
"#;

#[cfg(feature = "embed-kpar-libraries")]
#[test]
fn embedded_view_renderings_resolve_a_matrix_without_a_library_path() {
    assert!(
        embedded_entry("renderings").is_some(),
        "renderings must be present in generated KPAR registry"
    );
    assert!(
        !embedded_archive("renderings").unwrap_or(&[]).is_empty(),
        "the renderings are packed from this repository, so they are always embedded"
    );

    with_isolated_data_dir(|| {
        let temp = TempDir::new().expect("temp workspace");
        let model_path = temp.path().join("renderings-smoke.sysml");
        std::fs::write(&model_path, RENDERINGS_SMOKE_MODEL).expect("write smoke model");

        let cli = empty_cli();
        let doctor = perform_doctor(&cli).expect("doctor");
        let renderings =
            doctor_library(&doctor, "renderings").expect("renderings in doctor.kpar_libraries");
        assert_eq!(renderings.source_kind, "bundled");
        assert!(renderings.status.is_installed, "{:?}", renderings.status);

        let args = CheckArgs {
            path: model_path,
            workspace_root: None,
            format: OutputFormat::Json,
            warnings_as_errors: false,
            baseline: None,
            strict_diagnostics: false,
        };
        let report = perform_check(&cli, &args).expect("check");
        let codes = diagnostic_codes(&report);
        assert!(codes.is_empty(), "{codes:?}");
    });
}
