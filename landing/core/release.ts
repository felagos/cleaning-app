const REPOSITORY = "https://github.com/felagos/cleaning-app";

export type Release = {
  version: string;
  repository: string;
  license: string;
  /** Where problems are reported. */
  issues: string;
  /** What GitHub says of this version, with the hash of the installer. */
  page: string;
  download: string;
};

/** Where the code and the installer of a version are. */
export function releaseOf(version: string): Release {
  return {
    version,
    repository: REPOSITORY,
    license: `${REPOSITORY}/blob/master/LICENSE`,
    issues: `${REPOSITORY}/issues`,
    page: `${REPOSITORY}/releases/tag/v${version}`,
    download: `${REPOSITORY}/releases/download/v${version}/windows-cleaner-${version}-x64-setup.exe`,
  };
}
