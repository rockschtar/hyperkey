# Called by COPR ("make_srpm" build method) as root in a clean Fedora.
srpm:
	dnf -y install git cargo rpm-build
	git config --global --add safe.directory "$(CURDIR)"
	packaging/srpm.sh "$(outdir)"
