import fs from 'node:fs';
import path from 'node:path';
import { dialog, shell } from 'electron';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

class UpdateManager {
    constructor() {
        this.packagePath = path.join(__dirname, '../../package.json');
    }

    async checkForUpdate() {
        try {
            const projectPackage = JSON.parse(fs.readFileSync(this.packagePath, 'utf-8'));

            const repositoryUrl = `https://gitlab.com/api/v4/projects/${projectPackage.repository?.name?.replaceAll('/', '%2F')}`;
            const repository = await fetch(repositoryUrl).then(res => res.json());

            if (repository?.path_with_namespace !== projectPackage.repository?.name) {
                console.error('Repository name is not correct!');
                return null;
            }

            const packageApiUrl = repositoryUrl + `/repository/files/package.json?ref=main`;
            const packageFetchData = await fetch(packageApiUrl).then(res => res.text());

            if (!packageFetchData) {
                console.error('Package.json not found!');
                return null;
            }

            const packageData = JSON.parse(packageFetchData);
            const packageContent = Buffer.from(packageData.content, 'base64').toString('utf-8');
            const packageJson = JSON.parse(packageContent);

            const isRequireUpdate = packageJson?.version !== projectPackage?.version;

            if (isRequireUpdate) {
                const setupApiUrl = repositoryUrl + `/repository/files/versions/Youtube Music Discord RPC-v${packageJson?.version}-Setup.exe?ref=main`;
                const setupFetchData = await fetch(setupApiUrl).then(res => res.text());

                if (!setupFetchData) {
                    console.error('Setup.exe not found!');
                    return null;
                }

                return {
                    currentPackage: projectPackage,
                    newPackage: packageJson,
                    url: `https://gitlab.com/${projectPackage.repository?.name}/-/raw/main/versions/Youtube%20Music%20Discord%20RPC-v${packageJson?.version}-Setup.exe?ref_type=heads&inline=false`
                };
            }

            return null;
        } catch (error) {
            console.error('Update check failed:', error);
            return null;
        }
    }

    async showUpdateDialog(updateData) {
        const result = await dialog.showMessageBox({
            type: 'info',
            title: updateData.currentPackage.longname,
            message: `New version is available!`,
            buttons: ['Download New Version', 'Cancel'],
            defaultId: 0,
            cancelId: 1
        });

        if (result.response === 0) {
            return shell.openExternal(updateData.url);
        }

        return false;
    }
}

export default UpdateManager;