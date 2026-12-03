//! Settings read once at start-up from environment variables and the data
//! directory. Fields are private; read them through the getters.

use std::path::{Path, PathBuf};

use crate::constant::{DefaultSetting, EnvironmentName, ProviderEndpoint, SocialProvider};

#[derive(Clone, Debug)]
pub struct AppConfig {
    databaseUrl: String,
    dataDirectory: PathBuf,
    listenAddress: String,
    allowedOrigins: Vec<String>,
    migrationsDirectory: PathBuf,
    accessKey: String,
    sampleImagesDirectory: PathBuf,
    mlWorkerUrl: String,
    searchServiceUrl: String,
    docsDirectory: PathBuf,
    seedProductsPath: PathBuf,
    /// Set by tests: every provider endpoint becomes `<base>/<provider>/<step>`.
    providerEndpointBase: Option<String>,
    /// Whether `GOOGLE_CLIENT_ID`-style variables override `auth.local.json`.
    readsProviderEnvironment: bool,
}

impl AppConfig {
    pub fn new(databaseUrl: String, dataDirectory: PathBuf, accessKey: String) -> Self {
        Self {
            databaseUrl, dataDirectory,
            listenAddress: DefaultSetting::ListenAddress.getText().to_owned(),
            allowedOrigins: vec![DefaultSetting::FrontendOrigin.getText().to_owned()],
            migrationsDirectory: PathBuf::from(DefaultSetting::MigrationsDirectory.getText()),
            accessKey,
            sampleImagesDirectory: PathBuf::from(DefaultSetting::SampleImagesDirectory.getText()),
            mlWorkerUrl: DefaultSetting::MlWorkerUrl.getText().to_owned(),
            searchServiceUrl: DefaultSetting::SearchServiceUrl.getText().to_owned(),
            docsDirectory: PathBuf::from(DefaultSetting::DocsDirectory.getText()),
            seedProductsPath: PathBuf::from(DefaultSetting::SeedProducts.getText()),
            providerEndpointBase: None,
            readsProviderEnvironment: false,
        }
    }

    /// Reads the environment; the access key is the one the Python API made.
    pub fn loadFromEnvironment() -> Result<Self, String> {
        let databaseUrl = readVariable(EnvironmentName::DatabaseUrl)
            .ok_or_else(|| format!("{} is not set", EnvironmentName::DatabaseUrl.getText()))?;
        let dataDirectory = PathBuf::from(readVariable(EnvironmentName::DataDirectory)
            .unwrap_or_else(|| DefaultSetting::DataDirectory.getText().to_owned()));
        let accessKey = readAccessKey(&dataDirectory)?;
        let mut config = Self::new(databaseUrl, dataDirectory, accessKey);
        config.applyOptionalVariables();
        config.readsProviderEnvironment = true;
        Ok(config)
    }

    fn applyOptionalVariables(&mut self) {
        if let Some(address) = readVariable(EnvironmentName::ListenAddress) {
            self.listenAddress = address;
        }
        if let Some(origins) = readVariable(EnvironmentName::FrontendOrigins) {
            self.replaceAllowedOrigins(origins.split(',').map(str::trim).map(str::to_owned).collect());
        }
        if let Some(directory) = readVariable(EnvironmentName::MigrationsDirectory) {
            self.migrationsDirectory = PathBuf::from(directory);
        }
        self.applyStudioVariables();
    }

    fn applyStudioVariables(&mut self) {
        if let Some(directory) = readVariable(EnvironmentName::SampleImagesDirectory) {
            self.pointSampleImagesAt(PathBuf::from(directory));
        }
        if let Some(workerUrl) = readVariable(EnvironmentName::MlWorkerUrl) {
            self.pointMlWorkerAt(workerUrl);
        }
        self.applyAccountVariables();
    }

    fn applyAccountVariables(&mut self) {
        if let Some(searchUrl) = readVariable(EnvironmentName::SearchServiceUrl) {
            self.pointSearchServiceAt(searchUrl);
        }
        if let Some(directory) = readVariable(EnvironmentName::DocsDirectory) {
            self.pointDocsAt(PathBuf::from(directory));
        }
        if let Some(seedPath) = readVariable(EnvironmentName::SeedProducts) {
            self.pointSeedProductsAt(PathBuf::from(seedPath));
        }
    }

    /// The Python search service (`127.0.0.1:8788`), without a trailing slash.
    pub fn pointSearchServiceAt(&mut self, searchServiceUrl: String) {
        self.searchServiceUrl = searchServiceUrl.trim_end_matches('/').to_owned();
    }

    /// The folder with `TERMS.md` and `PRIVACY.md`.
    pub fn pointDocsAt(&mut self, docsDirectory: PathBuf) {
        self.docsDirectory = docsDirectory;
    }

    /// `barcode_products.json`, the goods every collector can find by barcode.
    pub fn pointSeedProductsAt(&mut self, seedProductsPath: PathBuf) {
        self.seedProductsPath = seedProductsPath;
    }

    /// Sends every social-login call to a stand-in provider (tests only).
    pub fn pointProvidersAt(&mut self, providerEndpointBase: String) {
        self.providerEndpointBase = Some(providerEndpointBase.trim_end_matches('/').to_owned());
    }

    /// Where the three sample sticker images are copied from at start-up.
    pub fn pointSampleImagesAt(&mut self, sampleImagesDirectory: PathBuf) {
        self.sampleImagesDirectory = sampleImagesDirectory;
    }

    /// The local AI worker (`ml_worker.py`) base URL, without a trailing slash.
    pub fn pointMlWorkerAt(&mut self, mlWorkerUrl: String) {
        self.mlWorkerUrl = mlWorkerUrl.trim_end_matches('/').to_owned();
    }

    pub fn replaceAllowedOrigins(&mut self, origins: Vec<String>) {
        self.allowedOrigins = origins.into_iter().filter(|origin| !origin.is_empty()).collect();
    }

    pub fn getDatabaseUrl(&self) -> &str {
        &self.databaseUrl
    }

    pub fn getDataDirectory(&self) -> &Path {
        &self.dataDirectory
    }

    pub fn getListenAddress(&self) -> &str {
        &self.listenAddress
    }

    pub fn getAllowedOrigins(&self) -> &[String] {
        &self.allowedOrigins
    }

    pub fn getMigrationsDirectory(&self) -> &Path {
        &self.migrationsDirectory
    }

    pub fn getAccessKey(&self) -> &str {
        &self.accessKey
    }

    pub fn getSampleImagesDirectory(&self) -> &Path {
        &self.sampleImagesDirectory
    }

    pub fn getMlWorkerUrl(&self) -> &str {
        &self.mlWorkerUrl
    }

    pub fn getSearchServiceUrl(&self) -> &str {
        &self.searchServiceUrl
    }

    pub fn getDocsDirectory(&self) -> &Path {
        &self.docsDirectory
    }

    pub fn getSeedProductsPath(&self) -> &Path {
        &self.seedProductsPath
    }

    pub fn readsProviderEnvironment(&self) -> bool {
        self.readsProviderEnvironment
    }

    /// The address of one login step for `provider`.
    pub fn getProviderEndpoint(&self, provider: SocialProvider, providerEndpoint: ProviderEndpoint) -> String {
        match &self.providerEndpointBase {
            Some(endpointBase) => format!("{endpointBase}/{}/{}", provider.getText(), providerEndpoint.getPathSegment()),
            None => provider.getEndpoint(providerEndpoint).to_owned(),
        }
    }

    pub fn isAllowedOrigin(&self, origin: &str) -> bool {
        self.allowedOrigins.iter().any(|allowed| allowed == origin)
    }
}

fn readVariable(name: EnvironmentName) -> Option<String> {
    std::env::var(name.getText()).ok().filter(|value| !value.trim().is_empty())
}

fn readAccessKey(dataDirectory: &Path) -> Result<String, String> {
    let keyPath = dataDirectory.join(DefaultSetting::AccessKeyFile.getText());
    if !keyPath.exists() {
        createAccessKey(&keyPath)?;
    }
    let contents = std::fs::read_to_string(&keyPath).map_err(|_| format!("{} could not be read", keyPath.display()))?;
    Ok(contents.trim().to_owned())
}

/// A new server signs visitor tokens with a fresh random key (an existing
/// server keeps the key the Python API made, so visitors stay signed in).
fn createAccessKey(keyPath: &Path) -> Result<(), String> {
    let describeFailure = |_| format!("{} could not be created", keyPath.display());
    if let Some(dataDirectory) = keyPath.parent() {
        std::fs::create_dir_all(dataDirectory).map_err(describeFailure)?;
    }
    let mut keyFile = std::fs::OpenOptions::new().write(true).create_new(true).open(keyPath).map_err(describeFailure)?;
    std::io::Write::write_all(&mut keyFile, crate::service::token_service::createUrlSafeSecret().as_bytes()).map_err(describeFailure)
}
